use crate::{Predicate, Value};

/* Assessment: a predicate evaluated against one observation, retaining the observation
behind every check so a result explains itself. Named conjunctions become scores.
https://www.anthropic.com/engineering/demystifying-evals-for-ai-agents
https://developers.openai.com/api/docs/guides/graders */
/// A predicate's result over an observation, keeping what it saw so the result explains itself.
#[derive(Clone, Debug, PartialEq, Hash)]
pub enum Assessment {
    /// One predicate evaluated against an observation.
    Check {
        /// The predicate that was evaluated.
        predicate: Predicate,
        /// The observation it was evaluated against.
        observation: Value,
    },
    /// Named assessments that pass only when every one passes.
    All {
        /// Each named assessment, in declaration order.
        checks: Vec<(String, Self)>,
    },
}

/// Named pass or fail results, in order.
pub type Scores = Vec<(String, bool)>;

impl Assessment {
    /// Evaluates `predicate` against `observation`, keeping named `All` checks as named parts.
    pub fn new(predicate: Predicate, observation: Value) -> Self {
        match predicate {
            Predicate::All { checks } => Self::All {
                checks: checks
                    .into_iter()
                    .map(|(name, check)| (name, Self::new(check, observation.clone())))
                    .collect(),
            },
            predicate => Self::Check {
                predicate,
                observation,
            },
        }
    }

    /// Returns whether the assessment holds.
    pub fn passed(&self) -> bool {
        match self {
            Self::Check {
                predicate,
                observation,
            } => predicate.holds(observation),
            Self::All { checks } => checks.iter().all(|(_, check)| check.passed()),
        }
    }

    /// Returns the observed value a single check read, if its path is present.
    pub fn observed(&self) -> Option<&Value> {
        match self {
            Self::Check {
                predicate,
                observation,
            } => predicate.path().and_then(|path| observation.get(path)),
            Self::All { .. } => None,
        }
    }

    /// Returns one score per named check, or a single `passed` score for a lone check.
    pub fn scores(&self) -> Scores {
        match self {
            Self::All { checks } => checks
                .iter()
                .map(|(name, check)| (name.clone(), check.passed()))
                .collect(),
            Self::Check { .. } => vec![("passed".into(), self.passed())],
        }
    }
}
