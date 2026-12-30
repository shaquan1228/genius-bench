use crate::support::{Shape, Variants, define_variants, identity, sum_type, wrapped};
use crate::{Predicate, Value, support, value};
use genius_bench_kernel as core;
use magnus::prelude::*;
use magnus::typed_data::Obj;
use magnus::{Error, RArray, RModule, Ruby, Value as RValue, function, method};

#[derive(Clone)]
pub(crate) struct Assessment(pub(crate) core::Assessment);
wrapped!(Assessment, core::Assessment);
sum_type!(Assessment, "Assessment", c"GeniusBench::Assessment");

impl Variants for Assessment {
    const SHAPE: Shape = &[
        ("Check", &["predicate", "observation"]),
        ("All", &["checks"]),
    ];

    fn variant(&self) -> usize {
        match self.0 {
            core::Assessment::Check { .. } => 0,
            core::Assessment::All { .. } => 1,
        }
    }

    fn field(&self, ruby: &Ruby, index: usize) -> Result<RValue, Error> {
        Ok(match (&self.0, index) {
            (core::Assessment::Check { predicate, .. }, 0) => {
                support::frozen(ruby, Predicate(predicate.clone())).as_value()
            }
            (core::Assessment::Check { observation, .. }, 1) => {
                support::frozen(ruby, Value(observation.clone())).as_value()
            }
            (core::Assessment::All { checks }, 0) => support::pairs(
                ruby,
                checks.iter().map(|(name, check)| {
                    (
                        name.clone(),
                        support::frozen(ruby, Assessment(check.clone())),
                    )
                }),
            )?
            .as_value(),
            _ => return Err(support::missing_variant_field(ruby, index)),
        })
    }

    fn build(ruby: &Ruby, variant: usize, fields: &[RValue]) -> Result<Self, Error> {
        Ok(Self(match variant {
            0 => core::Assessment::Check {
                predicate: <&Predicate>::try_convert(fields[0])?.0.clone(),
                observation: value::host_value(ruby, fields[1])?,
            },
            _ => core::Assessment::All {
                checks: support::named(ruby, fields[0], |item| {
                    Ok(<&Assessment>::try_convert(item)?.0.clone())
                })?,
            },
        }))
    }
}

fn assessment_new(ruby: &Ruby, args: &[RValue]) -> Result<Obj<Assessment>, Error> {
    let (predicate, observation): (Obj<Predicate>, RValue) =
        support::required(args, &["predicate", "observation"])?;
    Ok(support::frozen(
        ruby,
        Assessment(core::Assessment::new(
            predicate.0.clone(),
            value::host_value(ruby, observation)?,
        )),
    ))
}

fn assessment_passed(this: &Assessment) -> bool {
    this.0.passed()
}

fn assessment_observed(ruby: &Ruby, this: &Assessment) -> Option<Obj<Value>> {
    this.0
        .observed()
        .map(|value| support::frozen(ruby, Value(value.clone())))
}

fn assessment_scores(ruby: &Ruby, this: &Assessment) -> Result<RArray, Error> {
    support::pairs(ruby, this.0.scores())
}

pub(crate) fn define(ruby: &Ruby, module: RModule) -> Result<(), Error> {
    let object = ruby.class_object();

    let assessment = module.define_class("Assessment", object)?;
    identity!(assessment, Assessment);
    assessment.define_singleton_method("new", function!(assessment_new, -1))?;
    assessment.define_method("passed?", method!(assessment_passed, 0))?;
    assessment.define_method("observed", method!(assessment_observed, 0))?;
    assessment.define_method("scores", method!(assessment_scores, 0))?;
    define_variants!(ruby, assessment, Assessment);
    Ok(())
}
