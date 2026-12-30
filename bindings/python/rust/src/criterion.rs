use crate::file::SourceFile;
use crate::predicate::{Pred, Predicate};
use crate::support::{Plain, identity, list, pairs, record, tuple, variant};
use crate::value::{Value, host_fields, python};
use genius_bench_kernel as core;
use pyo3::prelude::*;
use pyo3::types::PyTuple;
use std::hash::Hash;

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

#[pyclass(module = "genius_bench._native", frozen, eq, hash, from_py_object)]
#[derive(Clone, PartialEq, Hash)]
pub(crate) struct Verifier(pub(crate) core::Verifier);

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
pub(crate) struct TextRule(pub(crate) core::TextRule);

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
pub(crate) struct Rubric(pub(crate) core::Rubric);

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
pub(crate) enum Criterion {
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
