mod assessment;
mod criterion;
mod failure;
mod file;
mod outcome;
mod predicate;
mod support;
mod task;
mod value;

use assessment::Assessment;
use criterion::{Criterion, Rubric, TextRule, Verifier};
use failure::{GradingError, Issue, ValidationError};
use file::SourceFile;
use genius_bench_kernel as core;
use outcome::{Outcome, Verification};
use predicate::Predicate;
use pyo3::prelude::*;
use support::tuple;
use task::{Case, Instruction, Reference, Task};
use value::{Record, Value};

#[pyfunction]
fn version() -> &'static str {
    core::version()
}

#[pyfunction]
fn source_hash() -> &'static str {
    core::source_hash()
}

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<Value>()?;
    module.add_class::<Record>()?;
    module.add_class::<Predicate>()?;
    module.add_class::<Verification>()?;
    module.add_class::<Outcome>()?;
    module.add_class::<Assessment>()?;
    module.add_class::<SourceFile>()?;
    module.add_class::<Instruction>()?;
    module.add_class::<Verifier>()?;
    module.add_class::<TextRule>()?;
    module.add_class::<Rubric>()?;
    module.add_class::<Criterion>()?;
    module.add_class::<Reference>()?;
    module.add_class::<Case>()?;
    module.add_class::<Issue>()?;
    module.add_class::<Task>()?;
    module.add("ValidationError", module.py().get_type::<ValidationError>())?;
    module.add("GradingError", module.py().get_type::<GradingError>())?;
    module.add(
        "REQUIRED_SCORES",
        tuple(module.py(), core::REQUIRED_SCORES.to_vec())?,
    )?;
    module.add("NESTING_LIMIT", core::NESTING_LIMIT)?;
    module.add_function(wrap_pyfunction!(version, module)?)?;
    module.add_function(wrap_pyfunction!(source_hash, module)?)?;
    Ok(())
}
