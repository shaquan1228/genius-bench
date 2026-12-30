use crate::support::Plain;
use crate::{
    Assessment, Criterion, Outcome, SourceFile, Value, Verification, Verifier, failure, predicate,
    support, value,
};
use genius_bench_kernel as core;
use pyo3::exceptions::PyTypeError;
use pyo3::gc::{PyTraverseError, PyVisit};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBool, PyTuple, PyType};
use std::hash::{Hash, Hasher};

impl Plain for core::Instruction {
    fn plain(&self) -> core::Value {
        support::record([("prompt", self.prompt.plain())])
    }
}

impl Plain for core::Reference {
    fn plain(&self) -> core::Value {
        support::record([
            ("edits", support::list(&self.edits)),
            ("completion", self.completion.clone()),
        ])
    }
}

impl Plain for core::Case {
    fn plain(&self) -> core::Value {
        support::record([
            ("case_id", self.case_id.plain()),
            ("prompt", self.prompt.plain()),
            ("files", support::list(&self.files)),
        ])
    }
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone, PartialEq, Hash)]
pub(crate) struct Instruction(pub(crate) core::Instruction);

#[pymethods]
impl Instruction {
    #[new]
    #[pyo3(signature = (*, prompt))]
    fn new(prompt: String) -> Self {
        Self(core::Instruction { prompt })
    }
    fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        value::python(py, &self.0.plain())
    }
    #[getter]
    fn prompt(&self) -> &str {
        &self.0.prompt
    }
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone, PartialEq, Hash)]
pub(crate) struct Reference(pub(crate) core::Reference);

#[pymethods]
impl Reference {
    #[new]
    #[pyo3(signature = (*, edits, completion))]
    fn new(edits: Vec<SourceFile>, completion: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self(core::Reference {
            edits: edits.into_iter().map(|file| file.0).collect(),
            completion: value::host_value(completion)?,
        }))
    }
    #[getter]
    fn edits(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        support::tuple(py, self.0.edits.iter().cloned().map(SourceFile).collect())
    }
    #[getter]
    fn completion(&self) -> Value {
        self.0.completion.clone().into()
    }
    fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        value::python(py, &self.0.plain())
    }
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone, PartialEq, Hash)]
pub(crate) struct Case(pub(crate) core::Case);

#[pymethods]
impl Case {
    #[getter]
    fn case_id(&self) -> &str {
        &self.0.case_id
    }
    fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        value::python(py, &self.0.plain())
    }
    #[getter]
    fn prompt(&self) -> &str {
        &self.0.prompt
    }
    #[getter]
    fn files(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        support::tuple(py, self.0.files.iter().cloned().map(SourceFile).collect())
    }
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, generic)]
pub(crate) struct Task {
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
            .map(|(name, value)| Ok((name, value::python(py, value)?)))
            .collect::<PyResult<Vec<_>>>()?;
        let observed = CHECK_OUTCOME
            .import(py, "genius_bench", "CheckOutcome")?
            .call1((
                outcome.changed_files(py)?,
                outcome.verification(),
                value::python(py, &outcome.0.response)?,
                support::tuple(py, facts)?,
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
            predicate::check_predicate_depth(predicate, 1)?;
        }
        let declaration = core::Task::new(
            id,
            fixture.into_iter().map(|file| file.0).collect(),
            instruction.0,
            declared,
            allowed_files,
            reference.0,
        )
        .map_err(|failure| failure::validation_error(py, failure))?;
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
        support::tuple(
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
        support::tuple(py, self.declaration.allowed_files().to_vec())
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
        value::python(
            py,
            &support::record([
                ("id", task.id().to_string().plain()),
                ("fixture", support::list(task.fixture())),
                ("instruction", task.instruction().plain()),
                ("criterion", criterion.plain()),
                ("allowed_files", support::list(task.allowed_files())),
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
                core::AssessFailure::Grading(error) => failure::grading_error(py, error),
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
