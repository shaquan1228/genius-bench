use crate::support;
use crate::support::{Plain, field, identity};
use genius_bench_kernel as core;
use pyo3::IntoPyObjectExt;
use pyo3::exceptions::{PyAttributeError, PyOverflowError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString, PyTuple};
use std::collections::HashSet;

pub(crate) fn check_value_depth(value: &core::Value, depth: usize) -> PyResult<()> {
    support::check_depth(depth + value.nesting_depth(), "Kernel value")
}

fn convert(
    value: &Bound<'_, PyAny>,
    active: &mut HashSet<usize>,
    depth: usize,
) -> PyResult<core::Value> {
    if let Some(native) = native_value(value, depth)? {
        return Ok(native);
    }
    if let Some(scalar) = scalar_value(value)? {
        return Ok(scalar);
    }
    let address = value.as_ptr() as usize;
    if !active.insert(address) {
        return Err(PyValueError::new_err("Cyclic kernel value"));
    }
    let result = nested_value(value, active, depth + 1);
    active.remove(&address);
    result
}

fn native_value(value: &Bound<'_, PyAny>, depth: usize) -> PyResult<Option<core::Value>> {
    let native = if let Ok(value) = value.extract::<Value>() {
        core::Value::from(value)
    } else if let Ok(record) = value.extract::<Record>() {
        core::Value::from(record)
    } else {
        return Ok(None);
    };
    check_value_depth(&native, depth)?;
    Ok(Some(native))
}

fn scalar_value(value: &Bound<'_, PyAny>) -> PyResult<Option<core::Value>> {
    if value.is_none() {
        return Ok(Some(core::Value::Null));
    }
    if value.is_instance_of::<PyBool>() {
        return Ok(Some(core::Value::Bool(value.extract()?)));
    }
    if value.is_instance_of::<PyInt>() {
        return Ok(Some(core::Value::Int(value.extract()?)));
    }
    if value.is_instance_of::<PyFloat>() {
        return Ok(Some(core::Value::Float(value.extract()?)));
    }
    if value.is_instance_of::<PyString>() {
        return Ok(Some(core::Value::String(value.extract()?)));
    }
    Ok(None)
}

fn nested_value(
    value: &Bound<'_, PyAny>,
    active: &mut HashSet<usize>,
    depth: usize,
) -> PyResult<core::Value> {
    support::check_depth(depth, "Kernel value")?;
    if let Ok(mapping) = value.cast::<PyDict>() {
        let snapshot: Vec<_> = mapping.iter().collect();
        return snapshot
            .into_iter()
            .map(|(name, item)| Ok((name.extract()?, convert(&item, active, depth)?)))
            .collect::<PyResult<_>>()
            .map(core::Value::Record);
    }
    if value.is_instance_of::<PyList>() || value.is_instance_of::<PyTuple>() {
        return support::sequence_snapshot(value)?
            .into_iter()
            .map(|item| convert(&item, active, depth))
            .collect::<PyResult<_>>()
            .map(core::Value::List);
    }
    match value.getattr("__kernel_value__") {
        Ok(method) => convert(&method.call0()?, active, depth),
        Err(error) if error.is_instance_of::<PyAttributeError>(value.py()) => {
            Err(PyTypeError::new_err(format!(
                "Unsupported kernel value: {}",
                value.get_type().name()?
            )))
        }
        Err(error) => Err(error),
    }
}

pub(crate) fn host_value(value: &Bound<'_, PyAny>) -> PyResult<core::Value> {
    convert(value, &mut HashSet::new(), 0)
}

pub(crate) fn host_fields(
    fields: Vec<(String, Bound<'_, PyAny>)>,
) -> PyResult<Vec<(String, core::Value)>> {
    fields
        .into_iter()
        .map(|(name, value)| Ok((name, host_value(&value)?)))
        .collect()
}

pub(crate) fn host_values(items: &Bound<'_, PyAny>, depth: usize) -> PyResult<Vec<core::Value>> {
    let mut active = HashSet::new();
    items
        .extract::<Vec<Bound<'_, PyAny>>>()?
        .iter()
        .map(|item| convert(item, &mut active, depth))
        .collect()
}

fn host_record(fields: &Bound<'_, PyAny>) -> PyResult<Vec<(String, core::Value)>> {
    let mut active = HashSet::new();
    support::sequence_snapshot(fields)?
        .into_iter()
        .map(|pair| pair.extract::<(String, Bound<'_, PyAny>)>())
        .collect::<PyResult<Vec<_>>>()?
        .into_iter()
        .map(|(name, item)| Ok((name, convert(&item, &mut active, 1)?)))
        .collect()
}

pub(crate) fn values<'py>(py: Python<'py>, items: &[core::Value]) -> PyResult<Bound<'py, PyAny>> {
    Ok(PyTuple::new(py, items.iter().cloned().map(Value::from))?.into_any())
}

pub(crate) fn named_values(
    py: Python<'_>,
    fields: &[(String, core::Value)],
) -> PyResult<Py<PyTuple>> {
    support::tuple(
        py,
        fields
            .iter()
            .map(|(name, value)| (name.clone(), Value::from(value.clone()))),
    )
}

impl Plain for core::Value {
    fn plain(&self) -> core::Value {
        self.clone()
    }
}

pub(crate) fn python<'py>(py: Python<'py>, value: &core::Value) -> PyResult<Bound<'py, PyAny>> {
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

field!(
    Data(core::Value),
    |input| host_value(&input)?,
    |value, py| Value::from(value.clone()).into_bound_py_any(py)
);

field!(
    Items(Vec<core::Value>),
    |input| host_values(&input, 1)?,
    |items, py| values(py, items)
);

field!(
    Fields(Vec<(String, core::Value)>),
    |input| host_record(&input)?,
    |fields, py| support::named(py, fields, Value::from)
);

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone)]
pub(crate) enum Value {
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
pub(crate) struct Record(pub(crate) Fields);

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
