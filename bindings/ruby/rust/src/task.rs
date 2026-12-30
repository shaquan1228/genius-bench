use crate::assessment::Assessment;
use crate::criterion::{Criterion, Verifier};
use crate::failure::{grading_error, validation_error};
use crate::file::{SourceFile, files};
use crate::outcome::{Outcome, Verification};
use crate::predicate::check_predicate_depth;
use crate::support::{
    Wrapped, boolean, frozen, identity, objects, required, string, strings, text, texts,
    unexpected, wrapped,
};
use crate::value::{Value, check_value_depth, host_value};
use genius_bench_kernel as core;
use magnus::prelude::*;
use magnus::typed_data::Obj;
use magnus::{Error, RArray, RModule, RString, Ruby, Value as RValue, function, method};
use std::hash::{Hash, Hasher};

#[magnus::wrap(class = "GeniusBench::Instruction", free_immediately, size)]
#[derive(Clone)]
struct Instruction(pub(crate) core::Instruction);
wrapped!(Instruction, core::Instruction);

fn instruction_new(ruby: &Ruby, args: &[RValue]) -> Result<Obj<Instruction>, Error> {
    let (prompt,): (RValue,) = required(args, &["prompt"])?;
    Ok(frozen(
        ruby,
        Instruction(core::Instruction {
            prompt: text(ruby, prompt)?,
        }),
    ))
}

fn instruction_prompt(ruby: &Ruby, this: &Instruction) -> RString {
    string(ruby, &this.0.prompt)
}

#[magnus::wrap(class = "GeniusBench::Reference", free_immediately, size)]
#[derive(Clone)]
struct Reference(pub(crate) core::Reference);
wrapped!(Reference, core::Reference);

fn reference_new(ruby: &Ruby, args: &[RValue]) -> Result<Obj<Reference>, Error> {
    let (edits, completion): (RValue, RValue) = required(args, &["edits", "completion"])?;
    Ok(frozen(
        ruby,
        Reference(core::Reference {
            edits: objects::<SourceFile>(ruby, edits)?
                .into_iter()
                .map(|file| file.0)
                .collect(),
            completion: host_value(ruby, completion)?,
        }),
    ))
}

fn reference_edits(ruby: &Ruby, this: &Reference) -> Result<RArray, Error> {
    files(ruby, &this.0.edits)
}

fn reference_completion(ruby: &Ruby, this: &Reference) -> Obj<Value> {
    frozen(ruby, Value(this.0.completion.clone()))
}

#[magnus::wrap(class = "GeniusBench::Case", free_immediately, size)]
#[derive(Clone)]
struct Case(pub(crate) core::Case);
wrapped!(Case, core::Case);

fn case_case_id(ruby: &Ruby, this: &Case) -> RString {
    string(ruby, &this.0.case_id)
}

fn case_prompt(ruby: &Ruby, this: &Case) -> RString {
    string(ruby, &this.0.prompt)
}

fn case_files(ruby: &Ruby, this: &Case) -> Result<RArray, Error> {
    files(ruby, &this.0.files)
}

#[magnus::wrap(class = "GeniusBench::Task", free_immediately, size)]
#[derive(Debug)]
struct Task(pub(crate) core::Task<Option<core::Criterion>>);

impl PartialEq for Task {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other) || (self.0.criterion().is_some() && self.0 == other.0)
    }
}

impl Hash for Task {
    fn hash<H: Hasher>(&self, state: &mut H) {
        if self.0.criterion().is_some() {
            self.0.hash(state);
        } else {
            std::ptr::hash(self, state);
        }
    }
}

impl Wrapped for Task {
    type Inner = Self;
    fn inner(&self) -> &Self {
        self
    }
}

fn task_new(ruby: &Ruby, args: &[RValue]) -> Result<Obj<Task>, Error> {
    let (id, fixture, instruction, criterion, allowed_files, reference): (
        RValue,
        RValue,
        Obj<Instruction>,
        RValue,
        RValue,
        Obj<Reference>,
    ) = required(
        args,
        &[
            "id",
            "fixture",
            "instruction",
            "criterion",
            "allowed_files",
            "reference",
        ],
    )?;
    let declared = if let Ok(criterion) = <&Criterion>::try_convert(criterion) {
        if let core::Criterion::State { predicate } = &criterion.0 {
            check_predicate_depth(ruby, predicate, 1)?;
        }
        Some(criterion.0.clone())
    } else if criterion.respond_to("call", false)? {
        None
    } else {
        return Err(unexpected(ruby, "a Criterion or a #call check", criterion));
    };
    let declaration = core::Task::new(
        text(ruby, id)?,
        objects::<SourceFile>(ruby, fixture)?
            .into_iter()
            .map(|file| file.0)
            .collect(),
        instruction.0.clone(),
        declared,
        texts(ruby, allowed_files)?,
        reference.0.clone(),
    )
    .map_err(|failure| validation_error(ruby, failure))?;
    let task = ruby.obj_wrap(Task(declaration));
    task.ivar_set("@criterion", criterion)?;
    task.freeze();
    Ok(task)
}

fn task_id(ruby: &Ruby, this: &Task) -> RString {
    string(ruby, this.0.id())
}

fn task_fixture(ruby: &Ruby, this: &Task) -> Result<RArray, Error> {
    files(ruby, this.0.fixture())
}

fn task_instruction(ruby: &Ruby, this: &Task) -> Obj<Instruction> {
    frozen(ruby, Instruction(this.0.instruction().clone()))
}

fn task_criterion(this: Obj<Task>) -> Result<RValue, Error> {
    this.ivar_get("@criterion")
}

fn task_allowed_files(ruby: &Ruby, this: &Task) -> Result<RArray, Error> {
    strings(ruby, this.0.allowed_files())
}

fn task_reference(ruby: &Ruby, this: &Task) -> Obj<Reference> {
    frozen(ruby, Reference(this.0.reference().clone()))
}

fn task_project(ruby: &Ruby, this: &Task) -> Obj<Case> {
    frozen(ruby, Case(this.0.project()))
}

fn task_checks(ruby: &Ruby, this: &Task) -> Option<Obj<Verifier>> {
    this.0
        .checks()
        .map(|verifier| frozen(ruby, Verifier(verifier.clone())))
}

fn task_reference_outcome(
    ruby: &Ruby,
    this: &Task,
    verification: Obj<Verification>,
) -> Result<Obj<Outcome>, Error> {
    check_value_depth(ruby, &this.0.reference().completion, 1)?;
    Ok(frozen(
        ruby,
        Outcome(this.0.reference_outcome(verification.0.clone())),
    ))
}

fn task_assess(ruby: &Ruby, this: Obj<Task>, args: &[RValue]) -> Result<Obj<Assessment>, Error> {
    let (outcome,): (Obj<Outcome>,) = required(args, &["outcome"])?;
    this.0
        .assess_with(&outcome.0, |_| {
            boolean(ruby, this.funcall("evaluate", (outcome,))?)
        })
        .map(|assessment| frozen(ruby, Assessment(assessment)))
        .map_err(|failure| match failure {
            core::AssessFailure::Grading(failure) => grading_error(ruby, failure),
            core::AssessFailure::Check(error) => error,
        })
}

pub(crate) fn define(ruby: &Ruby, module: RModule) -> Result<(), Error> {
    let object = ruby.class_object();

    let instruction = module.define_class("Instruction", object)?;
    identity!(instruction, Instruction);
    instruction.define_singleton_method("new", function!(instruction_new, -1))?;
    instruction.define_method("prompt", method!(instruction_prompt, 0))?;

    let reference = module.define_class("Reference", object)?;
    identity!(reference, Reference);
    reference.define_singleton_method("new", function!(reference_new, -1))?;
    reference.define_method("edits", method!(reference_edits, 0))?;
    reference.define_method("completion", method!(reference_completion, 0))?;

    let case = module.define_class("Case", object)?;
    identity!(case, Case);
    case.define_method("case_id", method!(case_case_id, 0))?;
    case.define_method("prompt", method!(case_prompt, 0))?;
    case.define_method("files", method!(case_files, 0))?;

    let task = module.define_class("Task", object)?;
    identity!(task, Task);
    task.define_singleton_method("new", function!(task_new, -1))?;
    task.define_method("id", method!(task_id, 0))?;
    task.define_method("fixture", method!(task_fixture, 0))?;
    task.define_method("instruction", method!(task_instruction, 0))?;
    task.define_method("criterion", method!(task_criterion, 0))?;
    task.define_method("allowed_files", method!(task_allowed_files, 0))?;
    task.define_method("reference", method!(task_reference, 0))?;
    task.define_method("project", method!(task_project, 0))?;
    task.define_method("checks", method!(task_checks, 0))?;
    task.define_method("assess", method!(task_assess, -1))?;
    task.define_private_method("reference_outcome", method!(task_reference_outcome, 1))?;
    Ok(())
}
