use crate::{GradingFailure, Value, support};

/* Outcome: what the harness observed, distinct from claims in a response. The
verification status stays typed so a harness fault is never an incorrect candidate;
open facts carry a tool trace, environment state, or anything else observed.
https://www.anthropic.com/engineering/demystifying-evals-for-ai-agents
https://docs.harborframework.com/tasks/verifier
https://arxiv.org/abs/2506.07982 (tau2-bench: state, actions, and messages per episode) */
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
/// What verification found, kept typed so a harness fault never reads as a failed candidate.
pub enum Verification {
    /// The task has no verifier, or it was not run.
    Unchecked,
    /// The verifier ran and the candidate passed.
    Passed,
    /// The verifier ran and the candidate failed.
    Failed,
    /// The candidate's submission was missing or malformed.
    InvalidSubmission,
    /// The verifier exceeded its timeout.
    TimedOut,
    /// The verification harness itself failed.
    HarnessError {
        /// What the harness reported.
        detail: String,
    },
}

impl Verification {
    /// Returns the snake_case status name used in observations.
    pub fn status(&self) -> &'static str {
        match self {
            Self::Unchecked => "unchecked",
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::InvalidSubmission => "invalid_submission",
            Self::TimedOut => "timed_out",
            Self::HarnessError { .. } => "harness_error",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Hash)]
/// What the harness observed after a candidate ran.
pub struct Outcome {
    /// Paths the candidate changed.
    pub changed_files: Vec<String>,
    /// The verification result.
    pub verification: Verification,
    /// The candidate's structured response.
    pub response: Value,
    /// Other named observations, such as a tool trace or environment state.
    pub facts: Vec<(String, Value)>,
}

impl Outcome {
    /// Creates an outcome with a null response and no facts.
    pub fn new(changed_files: Vec<String>, verification: Verification) -> Self {
        Self {
            changed_files,
            verification,
            response: Value::Null,
            facts: Vec::new(),
        }
    }

    pub(crate) fn ensure_gradable(&self) -> Result<(), GradingFailure> {
        if let Verification::HarnessError { detail } = &self.verification {
            return Err(GradingFailure::VerificationHarnessError {
                detail: detail.clone(),
            });
        }
        let deepest = self
            .facts
            .iter()
            .map(|(_, value)| value)
            .chain([&self.response])
            .map(Value::nesting_depth)
            .max()
            .unwrap_or(0);
        if !support::nests_within_limit(deepest) {
            return Err(GradingFailure::VerificationHarnessError {
                detail: format!("Outcome nesting exceeds {} levels", crate::NESTING_LIMIT),
            });
        }
        Ok(())
    }

    /// Returns the record predicates read: `changed_files`, `verification`, `response`, then each fact.
    pub fn observation(&self) -> Value {
        let mut fields = vec![
            (
                "changed_files".into(),
                Value::strings(self.changed_files.iter().cloned()),
            ),
            (
                "verification".into(),
                Value::String(self.verification.status().into()),
            ),
            ("response".into(), self.response.clone()),
        ];
        fields.extend(self.facts.iter().cloned());
        Value::Record(fields)
    }
}
