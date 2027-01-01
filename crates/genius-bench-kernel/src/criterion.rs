use crate::{File, Issue, Predicate, Value, support};

/* Verifier: an executable private check run on declared candidate inputs.
https://docs.harborframework.com/tasks/verifier */
/// A private executable check run on files the candidate produced.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Verifier {
    /// Fixture paths the verifier reads from the candidate's workspace.
    pub inputs: Vec<String>,
    /// Private files available to the verifier and hidden from the candidate.
    pub files: Vec<File>,
    /// Files available to the verifier and also shown to the candidate.
    pub tools: Vec<File>,
    /// The program and arguments to run.
    pub command: Vec<String>,
    /// Text written to the command's standard input.
    pub stdin: String,
    /// The longest the command may run, in seconds.
    pub timeout_seconds: i64,
}

impl Verifier {
    pub(crate) fn artifact_paths(&self) -> impl Iterator<Item = &str> {
        self.files
            .iter()
            .chain(&self.tools)
            .map(|file| file.path.as_str())
    }

    pub(crate) fn validate_configuration(&self, issues: &mut Vec<Issue>) {
        let paths = self
            .inputs
            .iter()
            .map(String::as_str)
            .chain(self.artifact_paths());
        if !support::unique(paths) {
            issues.push(Issue::new("verifier", "Overlapping verifier paths"));
        }
        if self.artifact_paths().any(|path| !File::is_valid_path(path)) {
            issues.push(Issue::new("verifier", "Invalid verifier path"));
        }
        if self.command.is_empty() || self.command.iter().any(String::is_empty) {
            issues.push(Issue::new("verifier.command", "Invalid verifier command"));
        }
        if self.timeout_seconds <= 0 {
            issues.push(Issue::new(
                "verifier.timeout_seconds",
                "Verifier timeout must be positive",
            ));
        }
    }
}

/* Rubric: expected response fields and a bounded-word text rule, this repository's
deterministic subset of a grading rubric.
https://github.com/openai/evals/blob/main/docs/eval-templates.md#example-model-graded-evals */
/// A word-count bound on one text field of the response.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TextRule {
    /// The response field holding the text.
    pub field: String,
    /// The fewest words allowed.
    pub min_words: i64,
    /// The most words allowed.
    pub max_words: i64,
}

/// Expected response fields plus an optional text rule.
#[derive(Clone, Debug, PartialEq, Hash)]
pub struct Rubric {
    /// Response fields and the values they must equal.
    pub expected: Vec<(String, Value)>,
    /// An optional word-count rule for one other response field.
    pub text_rule: Option<TextRule>,
}

impl Rubric {
    fn condition(&self) -> Predicate {
        let mut checks = vec![(
            "response".into(),
            Predicate::Present {
                path: vec!["response".into()],
            },
        )];
        for (field, expected) in &self.expected {
            let condition = Predicate::Equals {
                path: vec!["response".into(), field.clone()],
                expected: expected.clone(),
            };
            checks.push((field.clone(), condition));
        }
        if let Some(rule) = &self.text_rule {
            let condition = Predicate::Words {
                path: vec!["response".into(), rule.field.clone()],
                min_words: rule.min_words,
                max_words: rule.max_words,
            };
            checks.push(("text".into(), condition));
        }
        Predicate::All { checks }
    }

    pub(crate) fn validate(&self, issues: &mut Vec<Issue>) {
        if self.expected.is_empty() && self.text_rule.is_none() {
            issues.push(Issue::new("rubric", "Empty rubric"));
        }
        let too_deep = self
            .expected
            .iter()
            .any(|(_, value)| support::reaches_nesting_limit(value.nesting_depth()));
        if too_deep {
            issues.push(Issue::new("rubric.expected", "Value nesting exceeds limit"));
        }
        let Some(rule) = &self.text_rule else {
            return;
        };
        let field_is_already_expected = self.expected.iter().any(|(field, _)| field == &rule.field);
        if rule.min_words < 0 || rule.min_words > rule.max_words || field_is_already_expected {
            issues.push(Issue::new("rubric.text_rule", "Invalid text rule"));
        }
    }
}

/* Criterion: a declarative success condition applied by the grader: executable code, a
rubric over the response, or a predicate over the whole observation.
https://developers.openai.com/api/docs/guides/evals
https://arxiv.org/abs/2406.12045 (tau-bench: final state and required outputs) */
/// A declarative success condition: a verifier, a rubric, or a predicate over the outcome.
#[derive(Clone, Debug, PartialEq, Hash)]
pub enum Criterion {
    /// Correct when the verifier reports that the candidate's files pass.
    Code {
        /// The private check to run.
        verifier: Verifier,
    },
    /// Correct when the structured response satisfies the rubric.
    Answer {
        /// The expected fields and text rule.
        rubric: Rubric,
    },
    /// Correct when the predicate holds over the whole observation.
    State {
        /// The predicate over the observation.
        predicate: Predicate,
    },
}

impl Criterion {
    pub(crate) fn verifier(&self) -> Option<&Verifier> {
        match self {
            Self::Code { verifier } => Some(verifier),
            Self::Answer { .. } | Self::State { .. } => None,
        }
    }

    pub(crate) fn validate(&self, fixture_paths: &[&str], issues: &mut Vec<Issue>) {
        match self {
            Self::Code { verifier } => {
                if verifier.inputs.is_empty() {
                    issues.push(Issue::new(
                        "verifier.inputs",
                        "Verifier inputs cannot be empty",
                    ));
                }
                let missing_fixture_input = verifier
                    .inputs
                    .iter()
                    .any(|input| !fixture_paths.contains(&input.as_str()));
                if missing_fixture_input {
                    issues.push(Issue::new(
                        "verifier.inputs",
                        "Criteria read files missing from the fixture",
                    ));
                }
                let artifacts_overlap_fixture = verifier
                    .artifact_paths()
                    .any(|path| fixture_paths.contains(&path));
                if artifacts_overlap_fixture {
                    issues.push(Issue::new("verifier", "Verifier artifacts overlap fixture"));
                }
                verifier.validate_configuration(issues);
            }
            Self::Answer { rubric } => rubric.validate(issues),
            Self::State { predicate } => {
                if support::reaches_nesting_limit(predicate.nesting_depth()) {
                    issues.push(Issue::new("predicate", "Predicate nesting exceeds limit"));
                }
            }
        }
    }

    /// Returns the predicate this criterion grades correctness with.
    pub fn condition(&self) -> Predicate {
        match self {
            Self::Code { .. } => Predicate::Equals {
                path: vec!["verification".into()],
                expected: Value::String("passed".into()),
            },
            Self::Answer { rubric } => rubric.condition(),
            Self::State { predicate } => predicate.clone(),
        }
    }
}
