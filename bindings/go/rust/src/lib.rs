use genius_bench_kernel::{
    AssessFailure, Criterion, File, GradingFailure, Instruction, Outcome, Predicate, Reference,
    Scores, Task as CoreTask, ValidationFailure, Value, Verification,
};
use std::{
    convert::Infallible,
    mem::{offset_of, size_of},
    panic::{UnwindSafe, catch_unwind},
    ptr, slice, str,
};

#[repr(C)]
#[derive(Clone, Copy)]
struct Buffer<T> {
    data: *const T,
    len: usize,
}

impl<T> From<&[T]> for Buffer<T> {
    fn from(values: &[T]) -> Self {
        Self {
            data: if values.is_empty() {
                ptr::null()
            } else {
                values.as_ptr()
            },
            len: values.len(),
        }
    }
}

impl<T> Buffer<T> {
    fn read(&self) -> Result<&[T], Reply> {
        if self.len == 0 {
            return Ok(&[]);
        }
        if self.data.is_null()
            || !self.data.is_aligned()
            || self.len > isize::MAX as usize / size_of::<T>()
        {
            return Err(Reply::Invalid("Invalid input buffer"));
        }
        Ok(unsafe { slice::from_raw_parts(self.data, self.len) })
    }
}

type Text = Buffer<u8>;

impl From<&str> for Text {
    fn from(value: &str) -> Self {
        value.as_bytes().into()
    }
}

impl Text {
    fn string(&self) -> Result<String, Reply> {
        str::from_utf8(self.read()?)
            .map(str::to_owned)
            .map_err(|_| Reply::Invalid("Invalid UTF-8"))
    }
}

impl Buffer<Text> {
    fn strings(&self) -> Result<Vec<String>, Reply> {
        self.read()?.iter().map(Text::string).collect()
    }
}

#[repr(C)]
struct InputFile {
    path: Text,
    contents: Text,
}

impl Buffer<InputFile> {
    fn files(&self) -> Result<Vec<File>, Reply> {
        self.read()?
            .iter()
            .map(|file| {
                Ok(File {
                    path: file.path.string()?,
                    contents: file.contents.string()?,
                })
            })
            .collect()
    }
}

#[repr(C)]
struct InputValue {
    tag: u8,
    text: Text,
}

impl InputValue {
    const NULL: u8 = 0;
    const FALSE: u8 = 1;
    const TRUE: u8 = 2;
    const STRING: u8 = 3;

    fn value(&self) -> Result<Value, Reply> {
        match self.tag {
            Self::NULL => Ok(Value::Null),
            Self::FALSE => Ok(Value::Bool(false)),
            Self::TRUE => Ok(Value::Bool(true)),
            Self::STRING => Ok(Value::String(self.text.string()?)),
            _ => Err(Reply::Invalid("Invalid value tag")),
        }
    }
}

#[repr(C)]
struct InputTask {
    id: Text,
    prompt: Text,
    fixture: Buffer<InputFile>,
    edits: Buffer<InputFile>,
    predicate_path: Buffer<Text>,
    allowed_files: Buffer<Text>,
    completion: InputValue,
    expected: InputValue,
    criterion: u8,
}

type Task = CoreTask<Option<Criterion>>;

impl InputTask {
    const PRESENT: u8 = 0;
    const EQUALS: u8 = 1;
    const CHECK: u8 = 2;

    fn task(&self) -> Result<Task, Reply> {
        let id = self.id.string()?;
        let fixture = self.fixture.files()?;
        let instruction = Instruction {
            prompt: self.prompt.string()?,
        };
        let allowed_files = self.allowed_files.strings()?;
        let reference = Reference {
            edits: self.edits.files()?,
            completion: self.completion.value()?,
        };
        let declared = self.declared_criterion()?;
        Task::new(id, fixture, instruction, declared, allowed_files, reference)
            .map_err(Reply::Validation)
    }

    fn declared_criterion(&self) -> Result<Option<Criterion>, Reply> {
        let predicate = match self.criterion {
            Self::PRESENT => Predicate::Present {
                path: self.predicate_path.strings()?,
            },
            Self::EQUALS => Predicate::Equals {
                path: self.predicate_path.strings()?,
                expected: self.expected.value()?,
            },
            Self::CHECK => return Ok(None),
            _ => return Err(Reply::Invalid("Invalid criterion tag")),
        };
        Ok(Some(Criterion::State { predicate }))
    }
}

#[repr(C)]
struct InputVerification {
    tag: u8,
    detail: Text,
}

impl InputVerification {
    const UNCHECKED: u8 = 0;
    const PASSED: u8 = 1;
    const FAILED: u8 = 2;
    const INVALID_SUBMISSION: u8 = 3;
    const TIMED_OUT: u8 = 4;
    const HARNESS_ERROR: u8 = 5;

    fn verification(&self) -> Result<Verification, Reply> {
        match self.tag {
            Self::UNCHECKED => Ok(Verification::Unchecked),
            Self::PASSED => Ok(Verification::Passed),
            Self::FAILED => Ok(Verification::Failed),
            Self::INVALID_SUBMISSION => Ok(Verification::InvalidSubmission),
            Self::TIMED_OUT => Ok(Verification::TimedOut),
            Self::HARNESS_ERROR => Ok(Verification::HarnessError {
                detail: self.detail.string()?,
            }),
            _ => Err(Reply::Invalid("Invalid verification tag")),
        }
    }
}

#[repr(C)]
struct InputFact {
    name: Text,
    value: InputValue,
}

#[repr(C)]
struct InputOutcome {
    changed_files: Buffer<Text>,
    verification: InputVerification,
    response: InputValue,
    facts: Buffer<InputFact>,
}

const _: () = assert!(
    size_of::<InputValue>() == 24
        && size_of::<InputTask>() == 152
        && offset_of!(InputTask, criterion) == 144
        && size_of::<InputOutcome>() == 80
);

impl InputOutcome {
    fn outcome(&self) -> Result<Outcome, Reply> {
        Ok(Outcome {
            changed_files: self.changed_files.strings()?,
            verification: self.verification.verification()?,
            response: self.response.value()?,
            facts: self
                .facts
                .read()?
                .iter()
                .map(|fact| Ok((fact.name.string()?, fact.value.value()?)))
                .collect::<Result<_, Reply>>()?,
        })
    }
}

#[derive(Debug)]
enum Reply {
    Scores(Scores),
    Validation(ValidationFailure),
    Grading(GradingFailure),
    Invalid(&'static str),
}

fn boundary(call: impl FnOnce() -> Result<Option<Scores>, Reply> + UnwindSafe) -> *mut Reply {
    let reply = match catch_unwind(call) {
        Ok(Ok(None)) => return ptr::null_mut(),
        Ok(Ok(Some(scores))) => Reply::Scores(scores),
        Ok(Err(error)) => error,
        Err(_) => Reply::Invalid("Native grading panic"),
    };
    Box::into_raw(Box::new(reply))
}

#[unsafe(no_mangle)]
unsafe extern "C" fn genius_bench_go_new_task(
    input: *const InputTask,
    target: *mut *mut Task,
) -> *mut Reply {
    boundary(|| {
        let target = unsafe { target.as_mut() }.ok_or(Reply::Invalid("Missing task output"))?;
        *target = ptr::null_mut();
        let input = unsafe { input.as_ref() }.ok_or(Reply::Invalid("Missing task declaration"))?;
        *target = Box::into_raw(Box::new(input.task()?));
        Ok(None)
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn genius_bench_go_free_task(task: *mut Task) {
    if !task.is_null() {
        drop(unsafe { Box::from_raw(task) });
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn genius_bench_go_grade(
    task: *const Task,
    input: *const InputOutcome,
    correct: u8,
) -> *mut Reply {
    boundary(|| {
        let task = unsafe { task.as_ref() }.ok_or(Reply::Invalid("Missing task"))?;
        let input = unsafe { input.as_ref() }.ok_or(Reply::Invalid("Missing outcome"))?;
        let outcome = input.outcome()?;
        let assessment = task
            .assess_with(&outcome, |_| Ok::<_, Infallible>(correct != 0))
            .map_err(|AssessFailure::Grading(failure)| Reply::Grading(failure))?;
        Ok(Some(assessment.scores()))
    })
}

#[repr(C)]
struct ReplyInfo {
    tag: u8,
    count: usize,
    code: Text,
    detail: Text,
}

impl ReplyInfo {
    const SCORES: u8 = 0;
    const VALIDATION: u8 = 1;
    const GRADING: u8 = 2;
    const INVALID_INPUT: u8 = 3;
}

#[unsafe(no_mangle)]
unsafe extern "C" fn genius_bench_go_info(reply: *const Reply) -> ReplyInfo {
    let (tag, count, code, detail) = match unsafe { reply.as_ref() } {
        Some(Reply::Scores(scores)) => (ReplyInfo::SCORES, scores.len(), "", ""),
        Some(Reply::Validation(failure)) => (
            ReplyInfo::VALIDATION,
            failure.issues.len(),
            failure.case_id.as_deref().unwrap_or_default(),
            "",
        ),
        Some(Reply::Grading(failure)) => {
            let GradingFailure::VerificationHarnessError { detail } = failure;
            (ReplyInfo::GRADING, 0, failure.kind(), detail.as_str())
        }
        Some(Reply::Invalid(detail)) => (ReplyInfo::INVALID_INPUT, 0, "", *detail),
        None => (ReplyInfo::INVALID_INPUT, 0, "", "Missing grading result"),
    };
    ReplyInfo {
        tag,
        count,
        code: code.into(),
        detail: detail.into(),
    }
}

#[repr(C)]
struct Row {
    name: Text,
    message: Text,
    passed: u8,
}

#[unsafe(no_mangle)]
unsafe extern "C" fn genius_bench_go_get_row(reply: *const Reply, index: usize) -> Row {
    let row = match unsafe { reply.as_ref() } {
        Some(Reply::Scores(scores)) => scores
            .get(index)
            .map(|(name, passed)| (name.as_str(), "", *passed)),
        Some(Reply::Validation(failure)) => failure
            .issues
            .get(index)
            .map(|issue| (issue.field.as_str(), issue.message.as_str(), false)),
        _ => None,
    };
    let (name, message, passed) = row.unwrap_or(("", "", false));
    Row {
        name: name.into(),
        message: message.into(),
        passed: u8::from(passed),
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn genius_bench_go_free_result(reply: *mut Reply) {
    if !reply.is_null() {
        drop(unsafe { Box::from_raw(reply) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejected_declaration_returns_core_issues_before_grading() {
        let input = InputTask {
            id: "bad/id".into(),
            prompt: "".into(),
            fixture: (&[][..]).into(),
            edits: (&[][..]).into(),
            predicate_path: (&[][..]).into(),
            allowed_files: (&[][..]).into(),
            completion: InputValue {
                tag: InputValue::NULL,
                text: "".into(),
            },
            expected: InputValue {
                tag: InputValue::NULL,
                text: "".into(),
            },
            criterion: InputTask::PRESENT,
        };
        let mut task = ptr::dangling_mut();
        unsafe {
            let reply = genius_bench_go_new_task(&input, &mut task);
            assert!(task.is_null());
            let info = genius_bench_go_info(reply);
            assert_eq!((info.tag, info.count), (ReplyInfo::VALIDATION, 1));
            assert_eq!(info.code.read().unwrap(), b"bad/id");
            let issue = genius_bench_go_get_row(reply, 0);
            assert_eq!(issue.name.read().unwrap(), b"id");
            assert_eq!(issue.message.read().unwrap(), b"Invalid case identity");
            genius_bench_go_free_result(reply);
        }
    }

    #[test]
    fn null_inputs_produce_a_readable_binding_error() {
        let mut task = ptr::dangling_mut();
        unsafe {
            let reply = genius_bench_go_new_task(ptr::null(), &mut task);
            assert!(task.is_null());
            let info = genius_bench_go_info(reply);
            assert_eq!(info.tag, ReplyInfo::INVALID_INPUT);
            assert!(info.code.data.is_null());
            assert_eq!(info.detail.read().unwrap(), b"Missing task declaration");
            genius_bench_go_free_result(reply);
            genius_bench_go_free_result(ptr::null_mut());
            genius_bench_go_free_task(task);
        }
    }
}
