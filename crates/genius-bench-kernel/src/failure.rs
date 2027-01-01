use std::fmt;

/* Failures: a rejected declaration keeps every issue; a grading failure is a harness
fault, kept apart from an incorrect candidate.
https://www.anthropic.com/engineering/demystifying-evals-for-ai-agents */
/// One problem in a task declaration.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Issue {
    /// The declaration field at fault, such as `reference.edits`.
    pub field: String,
    /// What is wrong with it.
    pub message: String,
}

impl Issue {
    pub(crate) fn new(field: &str, message: &str) -> Self {
        Self {
            field: field.into(),
            message: message.into(),
        }
    }
}

/// A rejected task declaration, with every issue found.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ValidationFailure {
    /// The task ID, when one was declared.
    pub case_id: Option<String>,
    /// Every problem found in the declaration.
    pub issues: Vec<Issue>,
}

impl fmt::Display for ValidationFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(case_id) = &self.case_id {
            write!(formatter, "case {case_id:?}: ")?;
        }
        for (index, issue) in self.issues.iter().enumerate() {
            if index > 0 {
                formatter.write_str("; ")?;
            }
            write!(formatter, "{}: {}", issue.field, issue.message)?;
        }
        Ok(())
    }
}

impl std::error::Error for ValidationFailure {}

/// Why [`Task::assess_with`](crate::Task::assess_with) produced no assessment.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum AssessFailure<E> {
    /// The outcome could not be graded.
    Grading(GradingFailure),
    /// The caller's check returned an error.
    Check(E),
}

/// A harness fault that prevents grading, distinct from an incorrect candidate.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum GradingFailure {
    /// The harness failed to verify or bound the outcome.
    VerificationHarnessError {
        /// What the harness reported.
        detail: String,
    },
}

impl GradingFailure {
    /// Returns a stable snake_case name for the failure.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::VerificationHarnessError { .. } => "verification_harness_error",
        }
    }
}

impl fmt::Display for GradingFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::VerificationHarnessError { detail } => {
                write!(formatter, "Verification harness error: {detail}")
            }
        }
    }
}

impl std::error::Error for GradingFailure {}
