use genius_bench_kernel as core;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyList, PyTuple};

pub(crate) fn tuple<'py, T: IntoPyObject<'py>>(
    py: Python<'py>,
    items: impl IntoIterator<Item = T, IntoIter: ExactSizeIterator>,
) -> PyResult<Py<PyTuple>> {
    Ok(PyTuple::new(py, items)?.unbind())
}

pub(crate) fn check_depth(depth: usize, kind: &str) -> PyResult<()> {
    if depth > core::NESTING_LIMIT {
        Err(PyValueError::new_err(format!(
            "{kind} nesting exceeds {} levels",
            core::NESTING_LIMIT
        )))
    } else {
        Ok(())
    }
}

pub(crate) fn sequence_snapshot<'py>(
    value: &Bound<'py, PyAny>,
) -> PyResult<Vec<Bound<'py, PyAny>>> {
    if let Ok(items) = value.cast::<PyList>() {
        Ok(items.to_tuple().iter().collect())
    } else if let Ok(items) = value.cast::<PyTuple>() {
        Ok(items.iter().collect())
    } else {
        value.try_iter()?.collect()
    }
}

pub(crate) fn named<'py, C: Clone, B: IntoPyObject<'py>>(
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

pub(crate) trait Plain {
    fn plain(&self) -> core::Value;
}

pub(crate) fn record<const N: usize>(fields: [(&str, core::Value); N]) -> core::Value {
    core::Value::Record(
        fields
            .into_iter()
            .map(|(name, value)| (name.to_string(), value))
            .collect(),
    )
}

pub(crate) fn variant<const N: usize>(kind: &str, fields: [(&str, core::Value); N]) -> core::Value {
    let mut tagged = vec![("kind".to_string(), core::Value::String(kind.into()))];
    tagged.extend(fields.map(|(name, value)| (name.to_string(), value)));
    core::Value::Record(tagged)
}

pub(crate) fn list<T: Plain>(items: &[T]) -> core::Value {
    core::Value::List(items.iter().map(Plain::plain).collect())
}

pub(crate) fn pairs<T: Plain>(items: &[(String, T)]) -> core::Value {
    core::Value::List(
        items
            .iter()
            .map(|(name, item)| core::Value::List(vec![name.plain(), item.plain()]))
            .collect(),
    )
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

macro_rules! identity {
    ($type:ty, $core:ty) => {
        impl PartialEq for $type {
            fn eq(&self, other: &Self) -> bool {
                <$core>::from(self.clone()) == <$core>::from(other.clone())
            }
        }

        impl ::std::hash::Hash for $type {
            fn hash<H: ::std::hash::Hasher>(&self, state: &mut H) {
                <$core>::from(self.clone()).hash(state)
            }
        }
    };
}
pub(crate) use identity;

/* Variant fields hold core data, accept native Python input, and read back as tuples
of typed variants. PyO3 builds each variant's constructor and getters from these types.
https://pyo3.rs/v0.29.3/class#complex-enums */
macro_rules! field {
    ($name:ident($inner:ty), |$input:ident| $extract:expr, |$data:ident, $py:ident| $output:expr) => {
        #[derive(Clone)]
        pub(crate) struct $name(pub(crate) $inner);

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
pub(crate) use field;
