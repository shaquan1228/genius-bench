use genius_bench_kernel as core;
use pyo3::IntoPyObjectExt;
use pyo3::exceptions::{
    PyAttributeError, PyOverflowError, PyRuntimeError, PyTypeError, PyValueError,
};
use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString, PyTuple, PyType};
use std::collections::HashSet;
use std::hash::{Hash, Hasher};

pyo3::create_exception!(genius_bench._native, ValidationError, PyValueError);
pyo3::create_exception!(genius_bench._native, GradingError, PyRuntimeError);

fn tuple<'py, T: IntoPyObject<'py>>(py: Python<'py>, items: Vec<T>) -> PyResult<Py<PyTuple>> {
    Ok(PyTuple::new(py, items)?.unbind())
}

fn check_depth(depth: usize, kind: &str) -> PyResult<()> {
    if depth > core::NESTING_LIMIT {
        Err(PyValueError::new_err(format!(
            "{kind} nesting exceeds {} levels",
            core::NESTING_LIMIT
        )))
    } else {
        Ok(())
    }
}

fn check_value_depth(value: &core::Value, depth: usize) -> PyResult<()> {
    check_depth(depth + value.nesting_depth(), "Kernel value")
}

fn check_predicate_depth(predicate: &core::Predicate, depth: usize) -> PyResult<()> {
    check_depth(depth + predicate.nesting_depth(), "Predicate")
}

fn sequence_snapshot<'py>(value: &Bound<'py, PyAny>) -> PyResult<Vec<Bound<'py, PyAny>>> {
    if let Ok(items) = value.cast::<PyList>() {
        Ok(items.to_tuple().iter().collect())
    } else if let Ok(items) = value.cast::<PyTuple>() {
        Ok(items.iter().collect())
    } else {
        value.try_iter()?.collect()
    }
}

fn convert(
    value: &Bound<'_, PyAny>,
    active: &mut HashSet<usize>,
    depth: usize,
) -> PyResult<core::Value> {
    if let Ok(value) = value.extract::<PyRef<'_, Value>>() {
        let value = core::Value::from(value.clone());
        check_value_depth(&value, depth)?;
        return Ok(value);
    }
    if let Ok(record) = value.extract::<PyRef<'_, Record>>() {
        check_depth(depth + 1, "Kernel value")?;
        for (_, item) in &record.0.0 {
            check_value_depth(item, depth + 1)?;
        }
        return Ok(core::Value::Record(record.0.0.clone()));
    }
    if value.is_none() {
        return Ok(core::Value::Null);
    }
    if value.is_instance_of::<PyBool>() {
        return Ok(core::Value::Bool(value.extract()?));
    }
    if value.is_instance_of::<PyInt>() {
        return Ok(core::Value::Int(value.extract()?));
    }
    if value.is_instance_of::<PyFloat>() {
        return Ok(core::Value::Float(value.extract()?));
    }
    if value.is_instance_of::<PyString>() {
        return Ok(core::Value::String(value.extract()?));
    }
    let address = value.as_ptr() as usize;
    if !active.insert(address) {
        return Err(PyValueError::new_err("Cyclic kernel value"));
    }
    check_depth(depth + 1, "Kernel value")?;
    let result = if let Ok(mapping) = value.cast::<PyDict>() {
        mapping
            .iter()
            .collect::<Vec<_>>()
            .into_iter()
            .map(|(name, item)| {
                Ok((
                    name.extract::<String>()?,
                    convert(&item, active, depth + 1)?,
                ))
            })
            .collect::<PyResult<Vec<_>>>()
            .map(core::Value::Record)
    } else if value.is_instance_of::<PyList>() || value.is_instance_of::<PyTuple>() {
        sequence_snapshot(value)?
            .into_iter()
            .map(|item| convert(&item, active, depth + 1))
            .collect::<PyResult<Vec<_>>>()
            .map(core::Value::List)
    } else {
        match value.getattr("__kernel_value__") {
            Ok(method) => convert(&method.call0()?, active, depth + 1),
            Err(error) if error.is_instance_of::<PyAttributeError>(value.py()) => {
                Err(PyTypeError::new_err(format!(
                    "Unsupported kernel value: {}",
                    value.get_type().name()?
                )))
            }
            Err(error) => Err(error),
        }
    };
    active.remove(&address);
    result
}

fn host_value(value: &Bound<'_, PyAny>) -> PyResult<core::Value> {
    convert(value, &mut HashSet::new(), 0)
}

fn host_fields(fields: Vec<(String, Bound<'_, PyAny>)>) -> PyResult<Vec<(String, core::Value)>> {
    fields
        .into_iter()
        .map(|(name, value)| Ok((name, host_value(&value)?)))
        .collect()
}

fn host_values(items: &Bound<'_, PyAny>, depth: usize) -> PyResult<Vec<core::Value>> {
    let mut active = HashSet::new();
    items
        .extract::<Vec<Bound<'_, PyAny>>>()?
        .iter()
        .map(|item| convert(item, &mut active, depth))
        .collect()
}

fn host_record(fields: &Bound<'_, PyAny>) -> PyResult<Vec<(String, core::Value)>> {
    let mut active = HashSet::new();
    sequence_snapshot(fields)?
        .into_iter()
        .map(|pair| pair.extract::<(String, Bound<'_, PyAny>)>())
        .collect::<PyResult<Vec<_>>>()?
        .into_iter()
        .map(|(name, item)| Ok((name, convert(&item, &mut active, 1)?)))
        .collect()
}

fn nested(predicate: core::Predicate) -> PyResult<core::Predicate> {
    check_predicate_depth(&predicate, 1)?;
    Ok(predicate)
}

fn named<'py, C: Clone, B: IntoPyObject<'py>>(
    py: Python<'py>,
    items: &[(String, C)],
    wrap: impl Fn(C) -> B,
) -> PyResult<Bound<'py, PyAny>> {
    Ok(PyTuple::new(
        py,
        items
            .iter()
            .map(|(name, item)| (name.clone(), wrap(item.clone()))),
    )?
    .into_any())
}

fn values<'py>(py: Python<'py>, items: &[core::Value]) -> PyResult<Bound<'py, PyAny>> {
    Ok(PyTuple::new(py, items.iter().cloned().map(Value::from))?.into_any())
}

trait Plain {
    fn plain(&self) -> core::Value;
}

fn record<const N: usize>(fields: [(&str, core::Value); N]) -> core::Value {
    core::Value::Record(
        fields
            .into_iter()
            .map(|(name, value)| (name.to_string(), value))
            .collect(),
    )
}

fn variant<const N: usize>(kind: &str, fields: [(&str, core::Value); N]) -> core::Value {
    let mut tagged = vec![("kind".to_string(), core::Value::String(kind.into()))];
    tagged.extend(fields.map(|(name, value)| (name.to_string(), value)));
    core::Value::Record(tagged)
}

fn list<T: Plain>(items: &[T]) -> core::Value {
    core::Value::List(items.iter().map(Plain::plain).collect())
}

fn pairs<T: Plain>(items: &[(String, T)]) -> core::Value {
    core::Value::List(
        items
            .iter()
            .map(|(name, item)| core::Value::List(vec![name.plain(), item.plain()]))
            .collect(),
    )
}

impl Plain for core::Value {
    fn plain(&self) -> core::Value {
        self.clone()
    }
}

impl Plain for String {
    fn plain(&self) -> core::Value {
        core::Value::String(self.clone())
    }
}

impl<T: Plain> Plain for Option<T> {
    fn plain(&self) -> core::Value {
        self.as_ref().map_or(core::Value::Null, Plain::plain)
    }
}

impl Plain for core::Predicate {
    fn plain(&self) -> core::Value {
        match self {
            Self::Present { path } => variant("present", [("path", list(path))]),
            Self::Equals { path, expected } => variant(
                "equals",
                [("path", list(path)), ("expected", expected.clone())],
            ),
            Self::Within { path, allowed } => {
                variant("within", [("path", list(path)), ("allowed", list(allowed))])
            }
            Self::Contains { path, item } => {
                variant("contains", [("path", list(path)), ("item", item.clone())])
            }
            Self::Words {
                path,
                min_words,
                max_words,
            } => variant(
                "words",
                [
                    ("path", list(path)),
                    ("min_words", core::Value::Int(*min_words)),
                    ("max_words", core::Value::Int(*max_words)),
                ],
            ),
            Self::All { checks } => variant("all", [("checks", pairs(checks))]),
            Self::Any { checks } => variant("any", [("checks", pairs(checks))]),
            Self::Not { check } => variant("not", [("check", check.plain())]),
        }
    }
}

impl Plain for core::Verification {
    fn plain(&self) -> core::Value {
        match self {
            Self::HarnessError { detail } => variant(self.status(), [("detail", detail.plain())]),
            _ => variant(self.status(), []),
        }
    }
}

impl Plain for core::Outcome {
    fn plain(&self) -> core::Value {
        record([
            ("changed_files", list(&self.changed_files)),
            ("verification", self.verification.plain()),
            ("response", self.response.clone()),
            ("facts", pairs(&self.facts)),
        ])
    }
}

impl Plain for core::Assessment {
    fn plain(&self) -> core::Value {
        match self {
            Self::Check {
                predicate,
                observation,
            } => variant(
                "check",
                [
                    ("predicate", predicate.plain()),
                    ("observation", observation.clone()),
                ],
            ),
            Self::All { checks } => variant("all", [("checks", pairs(checks))]),
        }
    }
}

impl Plain for core::File {
    fn plain(&self) -> core::Value {
        record([
            ("path", self.path.plain()),
            ("contents", self.contents.plain()),
        ])
    }
}

impl Plain for core::Instruction {
    fn plain(&self) -> core::Value {
        record([("prompt", self.prompt.plain())])
    }
}

impl Plain for core::Verifier {
    fn plain(&self) -> core::Value {
        record([
            ("inputs", list(&self.inputs)),
            ("files", list(&self.files)),
            ("tools", list(&self.tools)),
            ("command", list(&self.command)),
            ("stdin", self.stdin.plain()),
            ("timeout_seconds", core::Value::Int(self.timeout_seconds)),
        ])
    }
}

impl Plain for core::TextRule {
    fn plain(&self) -> core::Value {
        record([
            ("field", self.field.plain()),
            ("min_words", core::Value::Int(self.min_words)),
            ("max_words", core::Value::Int(self.max_words)),
        ])
    }
}

impl Plain for core::Rubric {
    fn plain(&self) -> core::Value {
        record([
            ("expected", pairs(&self.expected)),
            ("text_rule", self.text_rule.plain()),
        ])
    }
}

impl Plain for core::Criterion {
    fn plain(&self) -> core::Value {
        match self {
            Self::Code { verifier } => variant("code", [("verifier", verifier.plain())]),
            Self::Answer { rubric } => variant("answer", [("rubric", rubric.plain())]),
            Self::State { predicate } => variant("state", [("predicate", predicate.plain())]),
        }
    }
}

impl Plain for core::Reference {
    fn plain(&self) -> core::Value {
        record([
            ("edits", list(&self.edits)),
            ("completion", self.completion.clone()),
        ])
    }
}

impl Plain for core::Case {
    fn plain(&self) -> core::Value {
        record([
            ("case_id", self.case_id.plain()),
            ("prompt", self.prompt.plain()),
            ("files", list(&self.files)),
        ])
    }
}

impl Plain for core::Issue {
    fn plain(&self) -> core::Value {
        record([
            ("field", self.field.plain()),
            ("message", self.message.plain()),
        ])
    }
}

fn python<'py>(py: Python<'py>, value: &core::Value) -> PyResult<Bound<'py, PyAny>> {
    match value {
        core::Value::Null => Ok(py.None().into_bound(py)),
        core::Value::Bool(value) => value.into_bound_py_any(py),
        core::Value::Int(value) => value.into_bound_py_any(py),
        core::Value::Float(value) => value.into_bound_py_any(py),
        core::Value::String(value) => value.into_bound_py_any(py),
        core::Value::List(items) => Ok(PyList::new(
            py,
            items
                .iter()
                .map(|item| python(py, item))
                .collect::<PyResult<Vec<_>>>()?,
        )?
        .into_any()),
        core::Value::Record(fields) => {
            let mapping = PyDict::new(py);
            for (name, item) in fields {
                if !mapping.contains(name)? {
                    mapping.set_item(name, python(py, item)?)?;
                }
            }
            Ok(mapping.into_any())
        }
    }
}

macro_rules! identity {
    ($type:ty, $core:ty) => {
        impl PartialEq for $type {
            fn eq(&self, other: &Self) -> bool {
                <$core>::from(self.clone()) == <$core>::from(other.clone())
            }
        }

        impl Hash for $type {
            fn hash<H: Hasher>(&self, state: &mut H) {
                <$core>::from(self.clone()).hash(state)
            }
        }
    };
}

/* Variant fields hold core data, accept native Python input, and read back as tuples
of typed variants. PyO3 builds each variant's constructor and getters from these types.
https://pyo3.rs/v0.29.3/class#complex-enums */
macro_rules! field {
    ($name:ident($inner:ty), |$input:ident| $extract:expr, |$data:ident, $py:ident| $output:expr) => {
        #[derive(Clone)]
        struct $name($inner);

        impl<'py> FromPyObject<'_, 'py> for $name {
            type Error = PyErr;
            fn extract($input: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
                Ok(Self($extract))
            }
        }

        impl<'py> IntoPyObject<'py> for &$name {
            type Target = PyAny;
            type Output = Bound<'py, PyAny>;
            type Error = PyErr;
            fn into_pyobject(self, $py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
                let $data = &self.0;
                $output
            }
        }
    };
}

field!(Path(Vec<String>), |input| input.extract()?, |path, py| Ok(
    PyTuple::new(py, path)?.into_any()
));
field!(
    Data(core::Value),
    |input| host_value(&input)?,
    |value, py| Value::from(value.clone()).into_bound_py_any(py)
);
field!(
    Allowed(Vec<core::Value>),
    |input| host_values(&input, 0)?,
    |items, py| values(py, items)
);
field!(
    Items(Vec<core::Value>),
    |input| host_values(&input, 1)?,
    |items, py| values(py, items)
);
field!(
    Fields(Vec<(String, core::Value)>),
    |input| host_record(&input)?,
    |fields, py| named(py, fields, Value::from)
);
field!(
    Pred(core::Predicate),
    |input| input.extract::<Predicate>()?.into(),
    |predicate, py| Predicate::from(predicate.clone()).into_bound_py_any(py)
);
field!(
    Operand(core::Predicate),
    |input| nested(input.extract::<Predicate>()?.into())?,
    |predicate, py| Predicate::from(predicate.clone()).into_bound_py_any(py)
);
field!(
    Checks(Vec<(String, core::Predicate)>),
    |input| input
        .extract::<Vec<(String, Predicate)>>()?
        .into_iter()
        .map(|(name, check)| Ok((name, nested(check.into())?)))
        .collect::<PyResult<_>>()?,
    |checks, py| named(py, checks, Predicate::from)
);
field!(
    Assessments(Vec<(String, core::Assessment)>),
    |input| input
        .extract::<Vec<(String, Assessment)>>()?
        .into_iter()
        .map(|(name, check)| (name, check.into()))
        .collect(),
    |checks, py| named(py, checks, Assessment::from)
);

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone)]
enum Value {
    Null {},
    #[pyo3(constructor = (*, value))]
    Bool {
        value: bool,
    },
    #[pyo3(constructor = (*, value))]
    Int {
        value: i64,
    },
    #[pyo3(constructor = (*, value))]
    Float {
        value: f64,
    },
    #[pyo3(constructor = (*, value))]
    String {
        value: String,
    },
    #[pyo3(constructor = (*, items))]
    List {
        items: Items,
    },
    #[pyo3(constructor = (*, fields))]
    Record {
        fields: Fields,
    },
}

identity!(Value, core::Value);

impl From<core::Value> for Value {
    fn from(value: core::Value) -> Self {
        match value {
            core::Value::Null => Self::Null {},
            core::Value::Bool(value) => Self::Bool { value },
            core::Value::Int(value) => Self::Int { value },
            core::Value::Float(value) => Self::Float { value },
            core::Value::String(value) => Self::String { value },
            core::Value::List(items) => Self::List {
                items: Items(items),
            },
            core::Value::Record(fields) => Self::Record {
                fields: Fields(fields),
            },
        }
    }
}

impl From<Value> for core::Value {
    fn from(value: Value) -> Self {
        match value {
            Value::Null {} => Self::Null,
            Value::Bool { value } => Self::Bool(value),
            Value::Int { value } => Self::Int(value),
            Value::Float { value } => Self::Float(value),
            Value::String { value } => Self::String(value),
            Value::List { items } => Self::List(items.0),
            Value::Record { fields } => Self::Record(fields.0),
        }
    }
}

#[pymethods]
impl Value {
    #[staticmethod]
    #[pyo3(signature = (*, value))]
    fn from_python(value: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(host_value(value)?.into())
    }
    #[pyo3(signature = (*, path))]
    fn get(&self, path: Vec<String>) -> Option<Self> {
        core::Value::from(self.clone())
            .get(&path)
            .cloned()
            .map(Self::from)
    }
    #[pyo3(signature = (*, other))]
    fn equal(&self, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        Ok(core::Value::from(self.clone()).equal(&host_value(other)?))
    }
    #[staticmethod]
    #[pyo3(signature = (*, value))]
    fn representable(value: &Bound<'_, PyAny>) -> PyResult<bool> {
        let py = value.py();
        match host_value(value) {
            Ok(_) => Ok(true),
            Err(error)
                if error.is_instance_of::<PyValueError>(py)
                    || error.is_instance_of::<PyTypeError>(py)
                    || error.is_instance_of::<PyOverflowError>(py) =>
            {
                Ok(false)
            }
            Err(error) => Err(error),
        }
    }
    fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        python(py, &core::Value::from(self.clone()))
    }
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone)]
struct Record(Fields);

impl From<Record> for core::Value {
    fn from(record: Record) -> Self {
        Self::Record(record.0.0)
    }
}

identity!(Record, core::Value);

#[pymethods]
impl Record {
    #[new]
    #[pyo3(signature = (*, fields))]
    fn new(fields: Fields) -> Self {
        Self(fields)
    }
    #[getter]
    fn fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        (&self.0).into_pyobject(py)
    }
    fn __kernel_value__(&self) -> Value {
        Value::Record {
            fields: self.0.clone(),
        }
    }
    fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        python(py, &core::Value::from(self.clone()))
    }
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone)]
enum Predicate {
    #[pyo3(constructor = (*, path))]
    Present { path: Path },
    #[pyo3(constructor = (*, path, expected))]
    Equals { path: Path, expected: Data },
    #[pyo3(constructor = (*, path, allowed))]
    Within { path: Path, allowed: Allowed },
    #[pyo3(constructor = (*, path, item))]
    Contains { path: Path, item: Data },
    #[pyo3(constructor = (*, path, min_words, max_words))]
    Words {
        path: Path,
        min_words: i64,
        max_words: i64,
    },
    #[pyo3(constructor = (*, checks))]
    All { checks: Checks },
    #[pyo3(constructor = (*, checks))]
    Any { checks: Checks },
    #[pyo3(constructor = (*, check))]
    Not { check: Operand },
}

identity!(Predicate, core::Predicate);

impl From<core::Predicate> for Predicate {
    fn from(predicate: core::Predicate) -> Self {
        match predicate {
            core::Predicate::Present { path } => Self::Present { path: Path(path) },
            core::Predicate::Equals { path, expected } => Self::Equals {
                path: Path(path),
                expected: Data(expected),
            },
            core::Predicate::Within { path, allowed } => Self::Within {
                path: Path(path),
                allowed: Allowed(allowed),
            },
            core::Predicate::Contains { path, item } => Self::Contains {
                path: Path(path),
                item: Data(item),
            },
            core::Predicate::Words {
                path,
                min_words,
                max_words,
            } => Self::Words {
                path: Path(path),
                min_words,
                max_words,
            },
            core::Predicate::All { checks } => Self::All {
                checks: Checks(checks),
            },
            core::Predicate::Any { checks } => Self::Any {
                checks: Checks(checks),
            },
            core::Predicate::Not { check } => Self::Not {
                check: Operand(*check),
            },
        }
    }
}

impl From<Predicate> for core::Predicate {
    fn from(predicate: Predicate) -> Self {
        match predicate {
            Predicate::Present { path } => Self::Present { path: path.0 },
            Predicate::Equals { path, expected } => Self::Equals {
                path: path.0,
                expected: expected.0,
            },
            Predicate::Within { path, allowed } => Self::Within {
                path: path.0,
                allowed: allowed.0,
            },
            Predicate::Contains { path, item } => Self::Contains {
                path: path.0,
                item: item.0,
            },
            Predicate::Words {
                path,
                min_words,
                max_words,
            } => Self::Words {
                path: path.0,
                min_words,
                max_words,
            },
            Predicate::All { checks } => Self::All { checks: checks.0 },
            Predicate::Any { checks } => Self::Any { checks: checks.0 },
            Predicate::Not { check } => Self::Not {
                check: Box::new(check.0),
            },
        }
    }
}

#[pymethods]
impl Predicate {
    #[pyo3(signature = (*, observation))]
    fn holds(&self, observation: &Bound<'_, PyAny>) -> PyResult<bool> {
        Ok(core::Predicate::from(self.clone()).holds(&host_value(observation)?))
    }
    fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        python(py, &core::Predicate::from(self.clone()).plain())
    }
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone)]
enum Verification {
    Unchecked {},
    Passed {},
    Failed {},
    InvalidSubmission {},
    TimedOut {},
    #[pyo3(constructor = (*, detail))]
    HarnessError {
        detail: String,
    },
}

identity!(Verification, core::Verification);

impl From<core::Verification> for Verification {
    fn from(verification: core::Verification) -> Self {
        match verification {
            core::Verification::Unchecked => Self::Unchecked {},
            core::Verification::Passed => Self::Passed {},
            core::Verification::Failed => Self::Failed {},
            core::Verification::InvalidSubmission => Self::InvalidSubmission {},
            core::Verification::TimedOut => Self::TimedOut {},
            core::Verification::HarnessError { detail } => Self::HarnessError { detail },
        }
    }
}

impl From<Verification> for core::Verification {
    fn from(verification: Verification) -> Self {
        match verification {
            Verification::Unchecked {} => Self::Unchecked,
            Verification::Passed {} => Self::Passed,
            Verification::Failed {} => Self::Failed,
            Verification::InvalidSubmission {} => Self::InvalidSubmission,
            Verification::TimedOut {} => Self::TimedOut,
            Verification::HarnessError { detail } => Self::HarnessError { detail },
        }
    }
}

#[pymethods]
impl Verification {
    #[getter]
    fn status(&self) -> &'static str {
        core::Verification::from(self.clone()).status()
    }
    fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        python(py, &core::Verification::from(self.clone()).plain())
    }
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone, PartialEq, Hash)]
struct Outcome(core::Outcome);

#[pymethods]
impl Outcome {
    #[new]
    #[pyo3(signature = (*, changed_files, verification, response, facts))]
    fn new(
        changed_files: Vec<String>,
        verification: Verification,
        response: &Bound<'_, PyAny>,
        facts: Vec<(String, Bound<'_, PyAny>)>,
    ) -> PyResult<Self> {
        let response = host_value(response)?;
        let facts = host_fields(facts)?;
        check_value_depth(&response, 1)?;
        for (_, value) in &facts {
            check_value_depth(value, 1)?;
        }
        Ok(Self(core::Outcome {
            changed_files,
            verification: verification.into(),
            response,
            facts,
        }))
    }
    #[getter]
    fn changed_files(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        tuple(py, self.0.changed_files.clone())
    }
    #[getter]
    fn verification(&self) -> Verification {
        self.0.verification.clone().into()
    }
    #[getter]
    fn response(&self) -> Value {
        self.0.response.clone().into()
    }
    #[getter]
    fn facts(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        tuple(
            py,
            self.0
                .facts
                .iter()
                .map(|(name, value)| (name.clone(), Value::from(value.clone())))
                .collect(),
        )
    }
    fn observation(&self) -> Value {
        self.0.observation().into()
    }
    fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        python(py, &self.0.plain())
    }
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone)]
enum Assessment {
    #[pyo3(constructor = (*, predicate, observation))]
    Check { predicate: Pred, observation: Data },
    #[pyo3(constructor = (*, checks))]
    All { checks: Assessments },
}

identity!(Assessment, core::Assessment);

impl From<core::Assessment> for Assessment {
    fn from(assessment: core::Assessment) -> Self {
        match assessment {
            core::Assessment::Check {
                predicate,
                observation,
            } => Self::Check {
                predicate: Pred(predicate),
                observation: Data(observation),
            },
            core::Assessment::All { checks } => Self::All {
                checks: Assessments(checks),
            },
        }
    }
}

impl From<Assessment> for core::Assessment {
    fn from(assessment: Assessment) -> Self {
        match assessment {
            Assessment::Check {
                predicate,
                observation,
            } => Self::Check {
                predicate: predicate.0,
                observation: observation.0,
            },
            Assessment::All { checks } => Self::All { checks: checks.0 },
        }
    }
}

#[pymethods]
impl Assessment {
    #[new]
    #[pyo3(signature = (*, predicate, observation))]
    fn new(py: Python<'_>, predicate: Pred, observation: Data) -> PyResult<Bound<'_, Self>> {
        Self::from(core::Assessment::new(predicate.0, observation.0)).into_pyobject(py)
    }
    fn passed(&self) -> bool {
        core::Assessment::from(self.clone()).passed()
    }
    fn observed(&self) -> Option<Value> {
        core::Assessment::from(self.clone())
            .observed()
            .cloned()
            .map(Value::from)
    }
    fn scores(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        tuple(py, core::Assessment::from(self.clone()).scores())
    }
    fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        python(py, &core::Assessment::from(self.clone()).plain())
    }
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone, PartialEq, Hash)]
struct SourceFile(core::File);

#[pymethods]
impl SourceFile {
    #[new]
    #[pyo3(signature = (*, path, contents))]
    fn new(path: String, contents: String) -> Self {
        Self(core::File { path, contents })
    }
    #[getter]
    fn path(&self) -> &str {
        &self.0.path
    }
    #[getter]
    fn contents(&self) -> &str {
        &self.0.contents
    }
    fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        python(py, &self.0.plain())
    }
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone, PartialEq, Hash)]
struct Instruction(core::Instruction);

#[pymethods]
impl Instruction {
    #[new]
    #[pyo3(signature = (*, prompt))]
    fn new(prompt: String) -> Self {
        Self(core::Instruction { prompt })
    }
    fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        python(py, &self.0.plain())
    }
    #[getter]
    fn prompt(&self) -> &str {
        &self.0.prompt
    }
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone, PartialEq, Hash)]
struct Verifier(core::Verifier);

#[pymethods]
impl Verifier {
    #[new]
    #[pyo3(signature = (*, inputs, files, tools, command, stdin, timeout_seconds))]
    fn new(
        inputs: Vec<String>,
        files: Vec<SourceFile>,
        tools: Vec<SourceFile>,
        command: Vec<String>,
        stdin: String,
        timeout_seconds: i64,
    ) -> Self {
        Self(core::Verifier {
            inputs,
            files: files.into_iter().map(|file| file.0).collect(),
            tools: tools.into_iter().map(|file| file.0).collect(),
            command,
            stdin,
            timeout_seconds,
        })
    }
    #[getter]
    fn inputs(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        tuple(py, self.0.inputs.clone())
    }
    #[getter]
    fn files(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        tuple(py, self.0.files.iter().cloned().map(SourceFile).collect())
    }
    #[getter]
    fn tools(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        tuple(py, self.0.tools.iter().cloned().map(SourceFile).collect())
    }
    #[getter]
    fn command(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        tuple(py, self.0.command.clone())
    }
    #[getter]
    fn stdin(&self) -> &str {
        &self.0.stdin
    }
    #[getter]
    fn timeout_seconds(&self) -> i64 {
        self.0.timeout_seconds
    }
    fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        python(py, &self.0.plain())
    }
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone, PartialEq, Hash)]
struct TextRule(core::TextRule);

#[pymethods]
impl TextRule {
    #[new]
    #[pyo3(signature = (*, field, min_words, max_words))]
    fn new(field: String, min_words: i64, max_words: i64) -> Self {
        Self(core::TextRule {
            field,
            min_words,
            max_words,
        })
    }
    #[getter]
    fn field(&self) -> &str {
        &self.0.field
    }
    #[getter]
    fn min_words(&self) -> i64 {
        self.0.min_words
    }
    #[getter]
    fn max_words(&self) -> i64 {
        self.0.max_words
    }
    fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        python(py, &self.0.plain())
    }
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone, PartialEq, Hash)]
struct Rubric(core::Rubric);

#[pymethods]
impl Rubric {
    #[new]
    #[pyo3(signature = (*, expected, text_rule))]
    fn new(
        expected: Vec<(String, Bound<'_, PyAny>)>,
        text_rule: Option<TextRule>,
    ) -> PyResult<Self> {
        Ok(Self(core::Rubric {
            expected: host_fields(expected)?,
            text_rule: text_rule.map(|rule| rule.0),
        }))
    }
    #[getter]
    fn expected(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        tuple(
            py,
            self.0
                .expected
                .iter()
                .map(|(name, value)| (name.clone(), Value::from(value.clone())))
                .collect(),
        )
    }
    #[getter]
    fn text_rule(&self) -> Option<TextRule> {
        self.0.text_rule.clone().map(TextRule)
    }
    fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        python(py, &self.0.plain())
    }
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone)]
enum Criterion {
    #[pyo3(constructor = (*, verifier))]
    Code { verifier: Verifier },
    #[pyo3(constructor = (*, rubric))]
    Answer { rubric: Rubric },
    #[pyo3(constructor = (*, predicate))]
    State { predicate: Pred },
}

identity!(Criterion, core::Criterion);

impl From<core::Criterion> for Criterion {
    fn from(criterion: core::Criterion) -> Self {
        match criterion {
            core::Criterion::Code { verifier } => Self::Code {
                verifier: Verifier(verifier),
            },
            core::Criterion::Answer { rubric } => Self::Answer {
                rubric: Rubric(rubric),
            },
            core::Criterion::State { predicate } => Self::State {
                predicate: Pred(predicate),
            },
        }
    }
}

impl From<Criterion> for core::Criterion {
    fn from(criterion: Criterion) -> Self {
        match criterion {
            Criterion::Code { verifier } => Self::Code {
                verifier: verifier.0,
            },
            Criterion::Answer { rubric } => Self::Answer { rubric: rubric.0 },
            Criterion::State { predicate } => Self::State {
                predicate: predicate.0,
            },
        }
    }
}

#[pymethods]
impl Criterion {
    fn condition(&self) -> Predicate {
        core::Criterion::from(self.clone()).condition().into()
    }
    fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        python(py, &core::Criterion::from(self.clone()).plain())
    }
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone, PartialEq, Hash)]
struct Reference(core::Reference);

#[pymethods]
impl Reference {
    #[new]
    #[pyo3(signature = (*, edits, completion))]
    fn new(edits: Vec<SourceFile>, completion: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self(core::Reference {
            edits: edits.into_iter().map(|file| file.0).collect(),
            completion: host_value(completion)?,
        }))
    }
    #[getter]
    fn edits(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        tuple(py, self.0.edits.iter().cloned().map(SourceFile).collect())
    }
    #[getter]
    fn completion(&self) -> Value {
        self.0.completion.clone().into()
    }
    fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        python(py, &self.0.plain())
    }
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone, PartialEq, Hash)]
struct Case(core::Case);

#[pymethods]
impl Case {
    #[getter]
    fn case_id(&self) -> &str {
        &self.0.case_id
    }
    fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        python(py, &self.0.plain())
    }
    #[getter]
    fn prompt(&self) -> &str {
        &self.0.prompt
    }
    #[getter]
    fn files(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        tuple(py, self.0.files.iter().cloned().map(SourceFile).collect())
    }
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone, PartialEq, Hash)]
struct Issue(core::Issue);

#[pymethods]
impl Issue {
    #[getter]
    fn field(&self) -> &str {
        &self.0.field
    }
    #[getter]
    fn message(&self) -> &str {
        &self.0.message
    }
    fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        python(py, &self.0.plain())
    }
}

fn validation_error(py: Python<'_>, failure: core::ValidationFailure) -> PyErr {
    let error = ValidationError::new_err(failure.to_string());
    let result = (|| -> PyResult<()> {
        error.value(py).setattr("case_id", failure.case_id)?;
        error.value(py).setattr(
            "issues",
            tuple(py, failure.issues.into_iter().map(Issue).collect())?,
        )?;
        Ok(())
    })();
    result.err().unwrap_or(error)
}

fn grading_error(py: Python<'_>, failure: core::GradingFailure) -> PyErr {
    let error = GradingError::new_err(failure.to_string());
    let kind = failure.kind();
    let core::GradingFailure::VerificationHarnessError { detail } = failure;
    let result = (|| -> PyResult<()> {
        error.value(py).setattr("failure", kind)?;
        error.value(py).setattr("detail", detail)?;
        Ok(())
    })();
    result.err().unwrap_or(error)
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, generic)]
struct Task {
    declaration: core::Task<Option<core::Criterion>>,
    criterion: Py<PyAny>,
}

impl PartialEq for Task {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
            || (self.declaration.criterion().is_some() && self.declaration == other.declaration)
    }
}

impl Hash for Task {
    fn hash<H: Hasher>(&self, state: &mut H) {
        if self.declaration.criterion().is_some() {
            self.declaration.hash(state);
        } else {
            std::ptr::hash(self, state);
        }
    }
}

impl Task {
    fn evaluate(&self, outcome: &Outcome, py: Python<'_>) -> PyResult<bool> {
        static CHECK_OUTCOME: PyOnceLock<Py<PyType>> = PyOnceLock::new();
        let facts = outcome
            .0
            .facts
            .iter()
            .map(|(name, value)| Ok((name, python(py, value)?)))
            .collect::<PyResult<Vec<_>>>()?;
        let observed = CHECK_OUTCOME
            .import(py, "genius_bench", "CheckOutcome")?
            .call1((
                outcome.changed_files(py)?,
                outcome.verification(),
                python(py, &outcome.0.response)?,
                tuple(py, facts)?,
            ))?;
        let decision = self.criterion.bind(py).call1((observed,))?;
        if !decision.is_instance_of::<PyBool>() {
            return Err(PyTypeError::new_err("criterion must return bool"));
        }
        decision.extract()
    }
}

#[pymethods]
impl Task {
    #[new]
    #[pyo3(signature = (*, id, fixture, instruction, criterion, allowed_files, reference))]
    fn new(
        id: String,
        fixture: Vec<SourceFile>,
        instruction: Instruction,
        criterion: Bound<'_, PyAny>,
        allowed_files: Vec<String>,
        reference: Reference,
    ) -> PyResult<Self> {
        let py = criterion.py();
        let declared = if let Ok(declared) = criterion.extract::<Criterion>() {
            Some(core::Criterion::from(declared))
        } else if criterion.is_callable() && !criterion.is_instance_of::<PyType>() {
            None
        } else {
            return Err(PyTypeError::new_err(
                "criterion must be a Criterion or a callable",
            ));
        };
        if let Some(core::Criterion::State { predicate }) = &declared {
            check_predicate_depth(predicate, 1)?;
        }
        let declaration = core::Task::new(
            id,
            fixture.into_iter().map(|file| file.0).collect(),
            instruction.0,
            declared,
            allowed_files,
            reference.0,
        )
        .map_err(|failure| validation_error(py, failure))?;
        Ok(Self {
            declaration,
            criterion: criterion.unbind(),
        })
    }
    fn __traverse__(&self, visit: PyVisit<'_>) -> Result<(), PyTraverseError> {
        visit.call(&self.criterion)
    }
    #[getter]
    fn criterion(&self, py: Python<'_>) -> Py<PyAny> {
        self.criterion.clone_ref(py)
    }
    #[getter]
    fn id(&self) -> &str {
        self.declaration.id()
    }
    #[getter]
    fn fixture(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        tuple(
            py,
            self.declaration
                .fixture()
                .iter()
                .cloned()
                .map(SourceFile)
                .collect(),
        )
    }
    #[getter]
    fn instruction(&self) -> Instruction {
        Instruction(self.declaration.instruction().clone())
    }
    #[getter]
    fn allowed_files(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        tuple(py, self.declaration.allowed_files().to_vec())
    }
    #[getter]
    fn reference(&self) -> Reference {
        Reference(self.declaration.reference().clone())
    }
    fn project(&self) -> Case {
        Case(self.declaration.project())
    }
    fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let task = &self.declaration;
        let criterion = task
            .criterion()
            .as_ref()
            .ok_or_else(|| PyTypeError::new_err("a Python criterion cannot be serialized"))?;
        python(
            py,
            &record([
                ("id", task.id().to_string().plain()),
                ("fixture", list(task.fixture())),
                ("instruction", task.instruction().plain()),
                ("criterion", criterion.plain()),
                ("allowed_files", list(task.allowed_files())),
                ("reference", task.reference().plain()),
            ]),
        )
    }

    fn checks(&self) -> Option<Verifier> {
        self.declaration.checks().cloned().map(Verifier)
    }

    #[pyo3(signature = (*, outcome))]
    fn assess(&self, outcome: PyRef<'_, Outcome>) -> PyResult<Assessment> {
        let py = outcome.py();
        self.declaration
            .assess_with(&outcome.0, |_| self.evaluate(&outcome, py))
            .map(Assessment::from)
            .map_err(|failure| match failure {
                core::AssessFailure::Grading(error) => grading_error(py, error),
                core::AssessFailure::Check(error) => error,
            })
    }

    #[pyo3(signature = (*, outcome))]
    fn grade(&self, outcome: PyRef<'_, Outcome>) -> PyResult<Py<PyTuple>> {
        let py = outcome.py();
        self.assess(outcome)?.scores(py)
    }

    #[pyo3(signature = (*, verification))]
    fn grade_reference(&self, py: Python<'_>, verification: Verification) -> PyResult<Py<PyTuple>> {
        let outcome = Outcome(self.declaration.reference_outcome(verification.into()));
        self.grade(Bound::new(py, outcome)?.borrow())
    }
}

#[pyfunction]
fn version() -> &'static str {
    core::version()
}

#[pyfunction]
fn source_hash() -> &'static str {
    core::source_hash()
}

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<Value>()?;
    module.add_class::<Record>()?;
    module.add_class::<Predicate>()?;
    module.add_class::<Verification>()?;
    module.add_class::<Outcome>()?;
    module.add_class::<Assessment>()?;
    module.add_class::<SourceFile>()?;
    module.add_class::<Instruction>()?;
    module.add_class::<Verifier>()?;
    module.add_class::<TextRule>()?;
    module.add_class::<Rubric>()?;
    module.add_class::<Criterion>()?;
    module.add_class::<Reference>()?;
    module.add_class::<Case>()?;
    module.add_class::<Issue>()?;
    module.add_class::<Task>()?;
    module.add("ValidationError", module.py().get_type::<ValidationError>())?;
    module.add("GradingError", module.py().get_type::<GradingError>())?;
    module.add(
        "REQUIRED_SCORES",
        tuple(module.py(), core::REQUIRED_SCORES.to_vec())?,
    )?;
    module.add("NESTING_LIMIT", core::NESTING_LIMIT)?;
    module.add_function(wrap_pyfunction!(version, module)?)?;
    module.add_function(wrap_pyfunction!(source_hash, module)?)?;
    Ok(())
}
