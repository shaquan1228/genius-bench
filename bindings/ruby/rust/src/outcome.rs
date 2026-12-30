use crate::support::{Shape, Variants, define_variants, identity, sum_type, wrapped};
use crate::{Value, support, value};
use genius_bench_kernel as core;
use magnus::prelude::*;
use magnus::typed_data::Obj;
use magnus::{Error, RArray, RModule, RString, Ruby, Value as RValue, function, method};

#[derive(Clone)]
pub(crate) struct Verification(pub(crate) core::Verification);
wrapped!(Verification, core::Verification);
sum_type!(Verification, "Verification", c"GeniusBench::Verification");

impl Variants for Verification {
    const SHAPE: Shape = &[
        ("Unchecked", &[]),
        ("Passed", &[]),
        ("Failed", &[]),
        ("InvalidSubmission", &[]),
        ("TimedOut", &[]),
        ("HarnessError", &["detail"]),
    ];

    fn variant(&self) -> usize {
        match self.0 {
            core::Verification::Unchecked => 0,
            core::Verification::Passed => 1,
            core::Verification::Failed => 2,
            core::Verification::InvalidSubmission => 3,
            core::Verification::TimedOut => 4,
            core::Verification::HarnessError { .. } => 5,
        }
    }

    fn field(&self, ruby: &Ruby, index: usize) -> Result<RValue, Error> {
        match (&self.0, index) {
            (core::Verification::HarnessError { detail }, 0) => {
                Ok(support::string(ruby, detail).as_value())
            }
            _ => Err(support::missing_variant_field(ruby, index)),
        }
    }

    fn build(ruby: &Ruby, variant: usize, fields: &[RValue]) -> Result<Self, Error> {
        Ok(Self(match variant {
            0 => core::Verification::Unchecked,
            1 => core::Verification::Passed,
            2 => core::Verification::Failed,
            3 => core::Verification::InvalidSubmission,
            4 => core::Verification::TimedOut,
            _ => core::Verification::HarnessError {
                detail: support::text(ruby, fields[0])?,
            },
        }))
    }
}

fn verification_status(ruby: &Ruby, this: &Verification) -> RString {
    support::string(ruby, this.0.status())
}

#[magnus::wrap(class = "GeniusBench::Outcome", free_immediately, size)]
#[derive(Clone)]
pub(crate) struct Outcome(pub(crate) core::Outcome);
wrapped!(Outcome, core::Outcome);

fn outcome_new(ruby: &Ruby, args: &[RValue]) -> Result<Obj<Outcome>, Error> {
    let (changed_files, verification, response, facts): (
        RValue,
        Obj<Verification>,
        RValue,
        RValue,
    ) = support::required(
        args,
        &["changed_files", "verification", "response", "facts"],
    )?;
    let response = value::host_value(ruby, response)?;
    value::check_value_depth(ruby, &response, 1)?;
    let facts = support::named(ruby, facts, |item| {
        let value = value::host_value(ruby, item)?;
        value::check_value_depth(ruby, &value, 1)?;
        Ok(value)
    })?;
    Ok(support::frozen(
        ruby,
        Outcome(core::Outcome {
            changed_files: support::texts(ruby, changed_files)?,
            verification: verification.0.clone(),
            response,
            facts,
        }),
    ))
}

fn outcome_changed_files(ruby: &Ruby, this: &Outcome) -> Result<RArray, Error> {
    support::strings(ruby, &this.0.changed_files)
}

fn outcome_verification(ruby: &Ruby, this: &Outcome) -> Obj<Verification> {
    support::frozen(ruby, Verification(this.0.verification.clone()))
}

fn outcome_response(ruby: &Ruby, this: &Outcome) -> Obj<Value> {
    support::frozen(ruby, Value(this.0.response.clone()))
}

fn outcome_facts(ruby: &Ruby, this: &Outcome) -> Result<RArray, Error> {
    value::named_values(ruby, &this.0.facts)
}

fn outcome_observation(ruby: &Ruby, this: &Outcome) -> Obj<Value> {
    support::frozen(ruby, Value(this.0.observation()))
}

pub(crate) fn define(ruby: &Ruby, module: RModule) -> Result<(), Error> {
    let object = ruby.class_object();

    let verification = module.define_class("Verification", object)?;
    identity!(verification, Verification);
    verification.define_method("status", method!(verification_status, 0))?;
    define_variants!(ruby, verification, Verification);

    let outcome = module.define_class("Outcome", object)?;
    identity!(outcome, Outcome);
    outcome.define_singleton_method("new", function!(outcome_new, -1))?;
    outcome.define_method("changed_files", method!(outcome_changed_files, 0))?;
    outcome.define_method("verification", method!(outcome_verification, 0))?;
    outcome.define_method("response", method!(outcome_response, 0))?;
    outcome.define_method("facts", method!(outcome_facts, 0))?;
    outcome.define_method("observation", method!(outcome_observation, 0))?;
    Ok(())
}
