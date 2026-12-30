use crate::Value;
use crate::support::{
    Shape, Variants, check_depth, define_variants, frozen, identity, integer,
    missing_variant_field, named, pairs, required, strings, sum_type, texts, wrapped,
};
use crate::value::{host_value, host_values, values};
use genius_bench_kernel as core;
use magnus::prelude::*;
use magnus::{Error, RArray, RModule, Ruby, Value as RValue, method};

pub(crate) fn check_predicate_depth(
    ruby: &Ruby,
    predicate: &core::Predicate,
    depth: usize,
) -> Result<(), Error> {
    check_depth(ruby, depth + predicate.nesting_depth(), "Predicate")
}

#[derive(Clone)]
pub(crate) struct Predicate(pub(crate) core::Predicate);
wrapped!(Predicate, core::Predicate);
sum_type!(Predicate, "Predicate", c"GeniusBench::Predicate");

impl Variants for Predicate {
    const SHAPE: Shape = &[
        ("Present", &["path"]),
        ("Equals", &["path", "expected"]),
        ("Within", &["path", "allowed"]),
        ("Contains", &["path", "item"]),
        ("Words", &["path", "min_words", "max_words"]),
        ("All", &["checks"]),
        ("Any", &["checks"]),
        ("Not", &["check"]),
    ];

    fn variant(&self) -> usize {
        match self.0 {
            core::Predicate::Present { .. } => 0,
            core::Predicate::Equals { .. } => 1,
            core::Predicate::Within { .. } => 2,
            core::Predicate::Contains { .. } => 3,
            core::Predicate::Words { .. } => 4,
            core::Predicate::All { .. } => 5,
            core::Predicate::Any { .. } => 6,
            core::Predicate::Not { .. } => 7,
        }
    }

    fn field(&self, ruby: &Ruby, index: usize) -> Result<RValue, Error> {
        if index == 0 {
            if let Some(path) = self.0.path() {
                return Ok(strings(ruby, path)?.as_value());
            }
        }
        let value = |value: &core::Value| frozen(ruby, Value(value.clone())).as_value();
        Ok(match (&self.0, index) {
            (core::Predicate::Equals { expected, .. }, 1) => value(expected),
            (core::Predicate::Within { allowed, .. }, 1) => values(ruby, allowed)?.as_value(),
            (core::Predicate::Contains { item, .. }, 1) => value(item),
            (core::Predicate::Words { min_words, .. }, 1) => {
                ruby.integer_from_i64(*min_words).as_value()
            }
            (core::Predicate::Words { max_words, .. }, 2) => {
                ruby.integer_from_i64(*max_words).as_value()
            }
            (core::Predicate::All { checks } | core::Predicate::Any { checks }, 0) => {
                predicates(ruby, checks)?.as_value()
            }
            (core::Predicate::Not { check }, 0) => {
                frozen(ruby, Predicate(*check.clone())).as_value()
            }
            _ => return Err(missing_variant_field(ruby, index)),
        })
    }

    fn build(ruby: &Ruby, variant: usize, fields: &[RValue]) -> Result<Self, Error> {
        let path = || texts(ruby, fields[0]);
        Ok(Self(match variant {
            0 => core::Predicate::Present { path: path()? },
            1 => core::Predicate::Equals {
                path: path()?,
                expected: host_value(ruby, fields[1])?,
            },
            2 => core::Predicate::Within {
                path: path()?,
                allowed: host_values(ruby, fields[1])?,
            },
            3 => core::Predicate::Contains {
                path: path()?,
                item: host_value(ruby, fields[1])?,
            },
            4 => core::Predicate::Words {
                path: path()?,
                min_words: integer(ruby, fields[1])?,
                max_words: integer(ruby, fields[2])?,
            },
            5 => core::Predicate::All {
                checks: nested_checks(ruby, fields[0])?,
            },
            6 => core::Predicate::Any {
                checks: nested_checks(ruby, fields[0])?,
            },
            _ => {
                let check = <&Predicate>::try_convert(fields[0])?.0.clone();
                check_predicate_depth(ruby, &check, 1)?;
                core::Predicate::Not {
                    check: Box::new(check),
                }
            }
        }))
    }
}

fn nested_checks(ruby: &Ruby, value: RValue) -> Result<Vec<(String, core::Predicate)>, Error> {
    let checks = named(ruby, value, |item| {
        Ok(<&Predicate>::try_convert(item)?.0.clone())
    })?;
    for (_, check) in &checks {
        check_predicate_depth(ruby, check, 1)?;
    }
    Ok(checks)
}

fn predicate_holds(ruby: &Ruby, this: &Predicate, args: &[RValue]) -> Result<bool, Error> {
    let (observation,): (RValue,) = required(args, &["observation"])?;
    Ok(this.0.holds(&host_value(ruby, observation)?))
}

fn predicates(ruby: &Ruby, checks: &[(String, core::Predicate)]) -> Result<RArray, Error> {
    pairs(
        ruby,
        checks
            .iter()
            .map(|(name, check)| (name.clone(), frozen(ruby, Predicate(check.clone())))),
    )
}

pub(crate) fn define(ruby: &Ruby, module: RModule) -> Result<(), Error> {
    let object = ruby.class_object();

    let predicate = module.define_class("Predicate", object)?;
    identity!(predicate, Predicate);
    predicate.define_method("holds?", method!(predicate_holds, -1))?;
    define_variants!(ruby, predicate, Predicate);
    Ok(())
}
