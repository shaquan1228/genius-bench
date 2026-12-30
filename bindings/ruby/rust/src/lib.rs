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
use criterion::{Criterion, Verifier};
use file::SourceFile;
use genius_bench_kernel as core;
use magnus::prelude::*;
use magnus::{Error, RString, Ruby, function};
use outcome::{Outcome, Verification};
use predicate::Predicate;
use value::Value;

fn version(ruby: &Ruby) -> RString {
    support::string(ruby, core::version())
}

fn source_hash(ruby: &Ruby) -> RString {
    support::string(ruby, core::source_hash())
}

#[magnus::init]
fn init(ruby: &Ruby) -> Result<(), Error> {
    let module = ruby.define_module("GeniusBench")?;
    failure::define(ruby, module)?;
    value::define(ruby, module)?;
    predicate::define(ruby, module)?;
    outcome::define(ruby, module)?;
    assessment::define(ruby, module)?;
    file::define(ruby, module)?;
    criterion::define(ruby, module)?;
    task::define(ruby, module)?;

    module.const_set("NESTING_LIMIT", core::NESTING_LIMIT)?;
    module.const_set(
        "REQUIRED_SCORES",
        support::array(
            ruby,
            core::REQUIRED_SCORES
                .iter()
                .map(|name| support::string(ruby, name)),
        )?,
    )?;
    module.define_singleton_method("version", function!(version, 0))?;
    module.define_singleton_method("source_hash", function!(source_hash, 0))?;
    Ok(())
}
