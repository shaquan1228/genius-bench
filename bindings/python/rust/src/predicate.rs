use crate::support::{Plain, check_depth, field, identity, list, named, pairs, variant};
use crate::value::{Data, host_value, host_values, python, values};
use genius_bench_kernel as core;
use pyo3::IntoPyObjectExt;
use pyo3::prelude::*;
use pyo3::types::PyTuple;

pub(crate) fn check_predicate_depth(predicate: &core::Predicate, depth: usize) -> PyResult<()> {
    check_depth(depth + predicate.nesting_depth(), "Predicate")
}

fn nested(predicate: core::Predicate) -> PyResult<core::Predicate> {
    check_predicate_depth(&predicate, 1)?;
    Ok(predicate)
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

field!(Path(Vec<String>), |input| input.extract()?, |path, py| Ok(
    PyTuple::new(py, path)?.into_any()
));

field!(
    Allowed(Vec<core::Value>),
    |input| host_values(&input, 0)?,
    |items, py| values(py, items)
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

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone)]
pub(crate) enum Predicate {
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
