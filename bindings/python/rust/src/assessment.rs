use crate::Value;
use crate::predicate::Pred;
use crate::support::{Plain, field, identity, named, pairs, tuple, variant};
use crate::value::{Data, python};
use genius_bench_kernel as core;
use pyo3::prelude::*;
use pyo3::types::PyTuple;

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
pub(crate) enum Assessment {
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
    pub(crate) fn scores(&self, py: Python<'_>) -> PyResult<Py<PyTuple>> {
        tuple(py, core::Assessment::from(self.clone()).scores())
    }
    fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        python(py, &core::Assessment::from(self.clone()).plain())
    }
}
