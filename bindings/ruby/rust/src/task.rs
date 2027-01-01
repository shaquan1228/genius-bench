use crate::support::{Wrapped, identity, wrapped};
use crate::{
    Assessment, Criterion, Outcome, SourceFile, Value, Verification, Verifier, failure, file,
    predicate, support, value,
};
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
    let (prompt,): (RValue,) = support::required(args, &["prompt"])?;
    Ok(support::frozen(
        ruby,
        Instruction(core::Instruction {
            prompt: support::text(ruby, prompt)?,
        }),
    ))
}

fn instruction_prompt(ruby: &Ruby, this: &Instruction) -> RString {
    support::string(ruby, &this.0.prompt)
}

#[magnus::wrap(class = "GeniusBench::Reference", free_immediately, size)]
#[derive(Clone)]
struct Reference(pub(crate) core::Reference);
wrapped!(Reference, core::Reference);

fn reference_new(ruby: &Ruby, args: &[RValue]) -> Result<Obj<Reference>, Error> {
    let (edits, completion): (RValue, RValue) = support::required(args, &["edits", "completion"])?;
    Ok(support::frozen(
        ruby,
        Reference(core::Reference {
            edits: support::objects::<SourceFile>(ruby, edits)?
                .into_iter()
                .map(|file| file.0)
                .collect(),
            completion: value::host_value(ruby, completion)?,
        }),
    ))
}

fn reference_edits(ruby: &Ruby, this: &Reference) -> Result<RArray, Error> {
    file::files(ruby, &this.0.edits)
}

fn reference_completion(ruby: &Ruby, this: &Reference) -> Obj<Value> {
    support::frozen(ruby, Value(this.0.completion.clone()))
}

#[magnus::wrap(class = "GeniusBench::Case", free_immediately, size)]
#[derive(Clone)]
struct Case(pub(crate) core::Case);
wrapped!(Case, core::Case);

fn case_case_id(ruby: &Ruby, this: &Case) -> RString {
    support::string(ruby, &this.0.case_id)
}

fn case_prompt(ruby: &Ruby, this: &Case) -> RString {
    support::string(ruby, &this.0.prompt)
}

fn case_files(ruby: &Ruby, this: &Case) -> Result<RArray, Error> {
    file::files(ruby, &this.0.files)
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

fn declared_criterion(ruby: &Ruby, criterion: RValue) -> Result<Option<core::Criterion>, Error> {
    if let Ok(Criterion(declared)) = <&Criterion>::try_convert(criterion) {
        if let core::Criterion::State { predicate } = declared {
            predicate::check_predicate_depth(ruby, predicate, 1)?;
        }
        return Ok(Some(declared.clone()));
    }
    if criterion.respond_to("call", false)? {
        return Ok(None);
    }
    Err(support::unexpected(
        ruby,
        "a Criterion or a #call check",
        criterion,
    ))
}

fn task_new(ruby: &Ruby, args: &[RValue]) -> Result<Obj<Task>, Error> {
    let (id, fixture, instruction, criterion, allowed_files, reference): (
        RValue,
        RValue,
        Obj<Instruction>,
        RValue,
        RValue,
        Obj<Reference>,
    ) = support::required(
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
    let declared = declared_criterion(ruby, criterion)?;
    let declaration = core::Task::new(
        support::text(ruby, id)?,
        support::objects::<SourceFile>(ruby, fixture)?
            .into_iter()
            .map(|file| file.0)
            .collect(),
        instruction.0.clone(),
        declared,
        support::texts(ruby, allowed_files)?,
        reference.0.clone(),
    )
    .map_err(|failure| failure::validation_error(ruby, failure))?;
    let task = ruby.obj_wrap(Task(declaration));
    task.ivar_set("@criterion", criterion)?;
    task.freeze();
    Ok(task)
}

fn task_id(ruby: &Ruby, this: &Task) -> RString {
    support::string(ruby, this.0.id())
}

fn task_fixture(ruby: &Ruby, this: &Task) -> Result<RArray, Error> {
    file::files(ruby, this.0.fixture())
}

fn task_instruction(ruby: &Ruby, this: &Task) -> Obj<Instruction> {
    support::frozen(ruby, Instruction(this.0.instruction().clone()))
}

fn task_criterion(this: Obj<Task>) -> Result<RValue, Error> {
    this.ivar_get("@criterion")
}

fn task_allowed_files(ruby: &Ruby, this: &Task) -> Result<RArray, Error> {
    support::strings(ruby, this.0.allowed_files())
}

fn task_reference(ruby: &Ruby, this: &Task) -> Obj<Reference> {
    support::frozen(ruby, Reference(this.0.reference().clone()))
}

fn task_project(ruby: &Ruby, this: &Task) -> Obj<Case> {
    support::frozen(ruby, Case(this.0.project()))
}

fn task_checks(ruby: &Ruby, this: &Task) -> Option<Obj<Verifier>> {
    this.0
        .checks()
        .map(|verifier| support::frozen(ruby, Verifier(verifier.clone())))
}

fn task_reference_outcome(
    ruby: &Ruby,
    this: &Task,
    verification: Obj<Verification>,
) -> Result<Obj<Outcome>, Error> {
    value::check_value_depth(ruby, &this.0.reference().completion, 1)?;
    Ok(support::frozen(
        ruby,
        Outcome(this.0.reference_outcome(verification.0.clone())),
    ))
}

fn task_assess(ruby: &Ruby, this: Obj<Task>, args: &[RValue]) -> Result<Obj<Assessment>, Error> {
    let (outcome,): (Obj<Outcome>,) = support::required(args, &["outcome"])?;
    this.0
        .assess_with(&outcome.0, |_| {
            support::boolean(ruby, this.funcall("evaluate", (outcome,))?)
        })
        .map(|assessment| support::frozen(ruby, Assessment(assessment)))
        .map_err(|failure| match failure {
            core::AssessFailure::Grading(failure) => failure::grading_error(ruby, failure),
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
