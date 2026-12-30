use crate::support::{Plain, field, identity};
use crate::value::Data;
use crate::{support, value};
use genius_bench_kernel as core;
use pyo3::IntoPyObjectExt;
use pyo3::prelude::*;
use pyo3::types::PyTuple;

pub(crate) fn check_predicate_depth(predicate: &core::Predicate, depth: usize) -> PyResult<()> {
    support::check_depth(depth + predicate.nesting_depth(), "Predicate")
}

fn nested(predicate: core::Predicate) -> PyResult<core::Predicate> {
    check_predicate_depth(&predicate, 1)?;
    Ok(predicate)
}

impl Plain for core::Predicate {
    fn plain(&self) -> core::Value {
        match self {
            Self::Present { path } => support::variant("present", [("path", support::list(path))]),
            Self::Equals { path, expected } => support::variant(
                "equals",
                [
                    ("path", support::list(path)),
                    ("expected", expected.clone()),
                ],
            ),
            Self::Within { path, allowed } => support::variant(
                "within",
                [
                    ("path", support::list(path)),
                    ("allowed", support::list(allowed)),
                ],
            ),
            Self::Contains { path, item } => support::variant(
                "contains",
                [("path", support::list(path)), ("item", item.clone())],
            ),
            Self::Words {
                path,
                min_words,
                max_words,
            } => support::variant(
                "words",
                [
                    ("path", support::list(path)),
                    ("min_words", core::Value::Int(*min_words)),
                    ("max_words", core::Value::Int(*max_words)),
                ],
            ),
            Self::All { checks } => support::variant("all", [("checks", support::pairs(checks))]),
            Self::Any { checks } => support::variant("any", [("checks", support::pairs(checks))]),
            Self::Not { check } => support::variant("not", [("check", check.plain())]),
        }
    }
}

field!(Path(Vec<String>), |input| input.extract()?, |path, py| Ok(
    PyTuple::new(py, path)?.into_any()
));

field!(
    Allowed(Vec<core::Value>),
    |input| value::host_values(&input, 0)?,
    |items, py| value::values(py, items)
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
    |checks, py| support::named(py, checks, Predicate::from)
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
        Ok(core::Predicate::from(self.clone()).holds(&value::host_value(observation)?))
    }
    fn to_python<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        value::python(py, &core::Predicate::from(self.clone()).plain())
    }
}
