use crate::support::{Plain, identity};
use crate::{Value, support, value};
use genius_bench_kernel as core;
use pyo3::prelude::*;
use pyo3::types::PyTuple;
use std::hash::Hash;

impl Plain for core::Verification {
    fn plain(&self) -> core::Value {
        match self {
            Self::HarnessError { detail } => {
                support::variant(self.status(), [("detail", detail.plain())])
            }
            _ => support::variant(self.status(), []),
        }
    }
}

impl Plain for core::Outcome {
    fn plain(&self) -> core::Value {
        support::record([
            ("changed_files", support::list(&self.changed_files)),
            ("verification", self.verification.plain()),
            ("response", self.response.clone()),
            ("facts", support::pairs(&self.facts)),
        ])
    }
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone)]
pub(crate) enum Verification {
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
        value::python(py, &core::Verification::from(self.clone()).plain())
    }
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone, PartialEq, Hash)]
pub(crate) struct Outcome(pub(crate) core::Outcome);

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
        let response = value::host_value(response)?;
        let facts = value::host_fields(facts)?;
        value::check_value_depth(&response, 1)?;
        for (_, value) in &facts {
            value::check_value_depth(value, 1)?;
        }
        Ok(Self(core::Outcome {
            changed_files,
            verification: verification.into(),
            response,
            facts,
        }))
    }
    #[getter]
    pub(crate) fn changed_files(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        support::tuple(py, self.0.changed_files.clone())
    }
    #[getter]
    pub(crate) fn verification(&self) -> Verification {
        self.0.verification.clone().into()
    }
    #[getter]
    fn response(&self) -> Value {
        self.0.response.clone().into()
    }
    #[getter]
    fn facts(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        support::tuple(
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
        value::python(py, &self.0.plain())
    }
}
