use crate::support::{Shape, Variants, define_variants, identity, sum_type, wrapped};
use crate::{Predicate, SourceFile, file, support, value};
use genius_bench_kernel as core;
use magnus::prelude::*;
use magnus::typed_data::Obj;
use magnus::{Error, RArray, RModule, RString, Ruby, Value as RValue, function, method};

#[magnus::wrap(class = "GeniusBench::Verifier", free_immediately, size)]
#[derive(Clone)]
pub(crate) struct Verifier(pub(crate) core::Verifier);
wrapped!(Verifier, core::Verifier);

fn verifier_new(ruby: &Ruby, args: &[RValue]) -> Result<Obj<Verifier>, Error> {
    let (inputs, files, tools, command, stdin, timeout_seconds): (
        RValue,
        RValue,
        RValue,
        RValue,
        RValue,
        RValue,
    ) = support::required(
        args,
        &[
            "inputs",
            "files",
            "tools",
            "command",
            "stdin",
            "timeout_seconds",
        ],
    )?;
    Ok(support::frozen(
        ruby,
        Verifier(core::Verifier {
            inputs: support::texts(ruby, inputs)?,
            files: support::objects::<SourceFile>(ruby, files)?
                .into_iter()
                .map(|file| file.0)
                .collect(),
            tools: support::objects::<SourceFile>(ruby, tools)?
                .into_iter()
                .map(|file| file.0)
                .collect(),
            command: support::texts(ruby, command)?,
            stdin: support::text(ruby, stdin)?,
            timeout_seconds: support::integer(ruby, timeout_seconds)?,
        }),
    ))
}

fn verifier_inputs(ruby: &Ruby, this: &Verifier) -> Result<RArray, Error> {
    support::strings(ruby, &this.0.inputs)
}

fn verifier_files(ruby: &Ruby, this: &Verifier) -> Result<RArray, Error> {
    file::files(ruby, &this.0.files)
}

fn verifier_tools(ruby: &Ruby, this: &Verifier) -> Result<RArray, Error> {
    file::files(ruby, &this.0.tools)
}

fn verifier_command(ruby: &Ruby, this: &Verifier) -> Result<RArray, Error> {
    support::strings(ruby, &this.0.command)
}

fn verifier_stdin(ruby: &Ruby, this: &Verifier) -> RString {
    support::string(ruby, &this.0.stdin)
}

fn verifier_timeout_seconds(this: &Verifier) -> i64 {
    this.0.timeout_seconds
}

#[magnus::wrap(class = "GeniusBench::TextRule", free_immediately, size)]
#[derive(Clone)]
struct TextRule(pub(crate) core::TextRule);
wrapped!(TextRule, core::TextRule);

fn text_rule_new(ruby: &Ruby, args: &[RValue]) -> Result<Obj<TextRule>, Error> {
    let (field, min_words, max_words): (RValue, RValue, RValue) =
        support::required(args, &["field", "min_words", "max_words"])?;
    Ok(support::frozen(
        ruby,
        TextRule(core::TextRule {
            field: support::text(ruby, field)?,
            min_words: support::integer(ruby, min_words)?,
            max_words: support::integer(ruby, max_words)?,
        }),
    ))
}

fn text_rule_field(ruby: &Ruby, this: &TextRule) -> RString {
    support::string(ruby, &this.0.field)
}

fn text_rule_min_words(this: &TextRule) -> i64 {
    this.0.min_words
}

fn text_rule_max_words(this: &TextRule) -> i64 {
    this.0.max_words
}

#[magnus::wrap(class = "GeniusBench::Rubric", free_immediately, size)]
#[derive(Clone)]
struct Rubric(pub(crate) core::Rubric);
wrapped!(Rubric, core::Rubric);

fn rubric_new(ruby: &Ruby, args: &[RValue]) -> Result<Obj<Rubric>, Error> {
    let (expected, text_rule): (RValue, Option<Obj<TextRule>>) =
        support::required(args, &["expected", "text_rule"])?;
    let expected = support::named(ruby, expected, |item| value::host_value(ruby, item))?;
    Ok(support::frozen(
        ruby,
        Rubric(core::Rubric {
            expected,
            text_rule: text_rule.map(|rule| rule.0.clone()),
        }),
    ))
}

fn rubric_expected(ruby: &Ruby, this: &Rubric) -> Result<RArray, Error> {
    value::named_values(ruby, &this.0.expected)
}

fn rubric_text_rule(ruby: &Ruby, this: &Rubric) -> Option<Obj<TextRule>> {
    this.0
        .text_rule
        .clone()
        .map(|rule| support::frozen(ruby, TextRule(rule)))
}

#[derive(Clone)]
pub(crate) struct Criterion(pub(crate) core::Criterion);
wrapped!(Criterion, core::Criterion);
sum_type!(Criterion, "Criterion", c"GeniusBench::Criterion");

impl Variants for Criterion {
    const SHAPE: Shape = &[
        ("Code", &["verifier"]),
        ("Answer", &["rubric"]),
        ("State", &["predicate"]),
    ];

    fn variant(&self) -> usize {
        match self.0 {
            core::Criterion::Code { .. } => 0,
            core::Criterion::Answer { .. } => 1,
            core::Criterion::State { .. } => 2,
        }
    }

    fn field(&self, ruby: &Ruby, index: usize) -> Result<RValue, Error> {
        Ok(match (&self.0, index) {
            (core::Criterion::Code { verifier }, 0) => {
                support::frozen(ruby, Verifier(verifier.clone())).as_value()
            }
            (core::Criterion::Answer { rubric }, 0) => {
                support::frozen(ruby, Rubric(rubric.clone())).as_value()
            }
            (core::Criterion::State { predicate }, 0) => {
                support::frozen(ruby, Predicate(predicate.clone())).as_value()
            }
            _ => return Err(support::missing_variant_field(ruby, index)),
        })
    }

    fn build(_ruby: &Ruby, variant: usize, fields: &[RValue]) -> Result<Self, Error> {
        Ok(Self(match variant {
            0 => core::Criterion::Code {
                verifier: <&Verifier>::try_convert(fields[0])?.0.clone(),
            },
            1 => core::Criterion::Answer {
                rubric: <&Rubric>::try_convert(fields[0])?.0.clone(),
            },
            _ => core::Criterion::State {
                predicate: <&Predicate>::try_convert(fields[0])?.0.clone(),
            },
        }))
    }
}

fn criterion_condition(ruby: &Ruby, this: &Criterion) -> Obj<Predicate> {
    support::frozen(ruby, Predicate(this.0.condition()))
}

pub(crate) fn define(ruby: &Ruby, module: RModule) -> Result<(), Error> {
    let object = ruby.class_object();

    let verifier = module.define_class("Verifier", object)?;
    identity!(verifier, Verifier);
    verifier.define_singleton_method("new", function!(verifier_new, -1))?;
    verifier.define_method("inputs", method!(verifier_inputs, 0))?;
    verifier.define_method("files", method!(verifier_files, 0))?;
    verifier.define_method("tools", method!(verifier_tools, 0))?;
    verifier.define_method("command", method!(verifier_command, 0))?;
    verifier.define_method("stdin", method!(verifier_stdin, 0))?;
    verifier.define_method("timeout_seconds", method!(verifier_timeout_seconds, 0))?;

    let text_rule = module.define_class("TextRule", object)?;
    identity!(text_rule, TextRule);
    text_rule.define_singleton_method("new", function!(text_rule_new, -1))?;
    text_rule.define_method("field", method!(text_rule_field, 0))?;
    text_rule.define_method("min_words", method!(text_rule_min_words, 0))?;
    text_rule.define_method("max_words", method!(text_rule_max_words, 0))?;

    let rubric = module.define_class("Rubric", object)?;
    identity!(rubric, Rubric);
    rubric.define_singleton_method("new", function!(rubric_new, -1))?;
    rubric.define_method("expected", method!(rubric_expected, 0))?;
    rubric.define_method("text_rule", method!(rubric_text_rule, 0))?;

    let criterion = module.define_class("Criterion", object)?;
    identity!(criterion, Criterion);
    criterion.define_method("condition", method!(criterion_condition, 0))?;
    define_variants!(ruby, criterion, Criterion);
    Ok(())
}
