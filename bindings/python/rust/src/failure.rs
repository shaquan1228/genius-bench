use crate::support::Plain;
use crate::{support, value};
use genius_bench_kernel as core;
use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use std::hash::Hash;

pyo3::create_exception!(genius_bench._native, ValidationError, PyValueError);
pyo3::create_exception!(genius_bench._native, GradingError, PyRuntimeError);

impl Plain for core::Issue {
    fn plain(&self) -> core::Value {
        support::record([
            ("field", self.field.plain()),
            ("message", self.message.plain()),
        ])
    }
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone, PartialEq, Hash)]
pub(crate) struct Issue(pub(crate) core::Issue);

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
        value::python(py, &self.0.plain())
    }
}

pub(crate) fn validation_error(py: Python<'_>, failure: core::ValidationFailure) -> PyErr {
    match build_validation_error(py, failure) {
        Ok(error) | Err(error) => error,
    }
}

fn build_validation_error(py: Python<'_>, failure: core::ValidationFailure) -> PyResult<PyErr> {
    let error = ValidationError::new_err(failure.to_string());
    let issues = support::tuple(py, failure.issues.into_iter().map(Issue))?;
    error.value(py).setattr("case_id", failure.case_id)?;
    error.value(py).setattr("issues", issues)?;
    Ok(error)
}

pub(crate) fn grading_error(py: Python<'_>, failure: core::GradingFailure) -> PyErr {
    match build_grading_error(py, failure) {
        Ok(error) | Err(error) => error,
    }
}

fn build_grading_error(py: Python<'_>, failure: core::GradingFailure) -> PyResult<PyErr> {
    let error = GradingError::new_err(failure.to_string());
    error.value(py).setattr("failure", failure.kind())?;
    let core::GradingFailure::VerificationHarnessError { detail } = failure;
    error.value(py).setattr("detail", detail)?;
    Ok(error)
}
