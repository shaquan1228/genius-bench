use crate::support::Plain;
use crate::{support, value};
use genius_bench_kernel as core;
use pyo3::prelude::*;
use pyo3::types::PyTuple;
use std::hash::Hash;

impl Plain for core::File {
    fn plain(&self) -> core::Value {
        support::record([
            ("path", self.path.plain()),
            ("contents", self.contents.plain()),
        ])
    }
}

pub(crate) fn files(py: Python<'_>, items: &[core::File]) -> PyResult<Py<PyTuple>> {
    support::tuple(py, items.iter().cloned().map(SourceFile))
}

pub(crate) fn core_files(items: Vec<SourceFile>) -> Vec<core::File> {
    items.into_iter().map(|file| file.0).collect()
}

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone, PartialEq, Hash)]
pub(crate) struct SourceFile(pub(crate) core::File);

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
        value::python(py, &self.0.plain())
    }
}
