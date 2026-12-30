use crate::support;
use crate::support::{identity, wrapped};
use genius_bench_kernel as core;
use magnus::prelude::*;
use magnus::value::Lazy;
use magnus::{Error, ExceptionClass, RModule, RObject, RString, Ruby, Value as RValue, method};

static VALIDATION_ERROR: Lazy<ExceptionClass> =
    Lazy::new(|ruby| error_class(ruby, "ValidationError"));
static GRADING_ERROR: Lazy<ExceptionClass> = Lazy::new(|ruby| error_class(ruby, "GradingError"));

fn error_class(ruby: &Ruby, name: &str) -> ExceptionClass {
    ruby.class_object()
        .const_get::<_, RModule>("GeniusBench")
        .and_then(|module| module.const_get(name))
        .expect("GeniusBench error classes are defined at initialization")
}

#[magnus::wrap(class = "GeniusBench::Issue", free_immediately, size)]
#[derive(Clone)]
struct Issue(pub(crate) core::Issue);
wrapped!(Issue, core::Issue);

fn issue_field(ruby: &Ruby, this: &Issue) -> RString {
    support::string(ruby, &this.0.field)
}

fn issue_message(ruby: &Ruby, this: &Issue) -> RString {
    support::string(ruby, &this.0.message)
}

pub(crate) fn validation_error(ruby: &Ruby, failure: core::ValidationFailure) -> Error {
    let class = ruby.get_inner(&VALIDATION_ERROR);
    let message = failure.to_string();
    let build = || -> Result<Error, Error> {
        let exception = class.new_instance((message.as_str(),))?;
        let object = RObject::try_convert(exception.as_value())?;
        object.ivar_set(
            "@case_id",
            failure
                .case_id
                .as_deref()
                .map(|id| support::string(ruby, id)),
        )?;
        object.ivar_set(
            "@issues",
            support::array(
                ruby,
                failure
                    .issues
                    .iter()
                    .map(|issue| support::frozen(ruby, Issue(issue.clone()))),
            )?,
        )?;
        Ok(exception.into())
    };
    match build() {
        Ok(error) | Err(error) => error,
    }
}

pub(crate) fn grading_error(ruby: &Ruby, failure: core::GradingFailure) -> Error {
    let class = ruby.get_inner(&GRADING_ERROR);
    let message = failure.to_string();
    let core::GradingFailure::VerificationHarnessError { detail } = &failure;
    let build = || -> Result<Error, Error> {
        let exception = class.new_instance((message.as_str(),))?;
        let object = RObject::try_convert(exception.as_value())?;
        object.ivar_set("@failure", support::string(ruby, failure.kind()))?;
        object.ivar_set("@detail", support::string(ruby, detail))?;
        Ok(exception.into())
    };
    match build() {
        Ok(error) | Err(error) => error,
    }
}

fn error_case_id(this: RObject) -> Result<RValue, Error> {
    this.ivar_get("@case_id")
}

fn error_issues(this: RObject) -> Result<RValue, Error> {
    this.ivar_get("@issues")
}

fn error_failure(this: RObject) -> Result<RValue, Error> {
    this.ivar_get("@failure")
}

fn error_detail(this: RObject) -> Result<RValue, Error> {
    this.ivar_get("@detail")
}

pub(crate) fn define(ruby: &Ruby, module: RModule) -> Result<(), Error> {
    let object = ruby.class_object();

    let validation_error = module.define_error("ValidationError", ruby.exception_arg_error())?;
    validation_error.define_method("case_id", method!(error_case_id, 0))?;
    validation_error.define_method("issues", method!(error_issues, 0))?;
    let grading_error = module.define_error("GradingError", ruby.exception_runtime_error())?;
    grading_error.define_method("failure", method!(error_failure, 0))?;
    grading_error.define_method("detail", method!(error_detail, 0))?;
    Lazy::force(&VALIDATION_ERROR, ruby);
    Lazy::force(&GRADING_ERROR, ruby);

    let issue = module.define_class("Issue", object)?;
    identity!(issue, Issue);
    issue.define_method("field", method!(issue_field, 0))?;
    issue.define_method("message", method!(issue_message, 0))?;
    Ok(())
}
