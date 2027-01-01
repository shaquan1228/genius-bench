use crate::{
    AssessFailure, Assessment, Criterion, File, GradingFailure, Issue, Outcome, Predicate,
    REQUIRED_SCORES, Scores, ValidationFailure, Value, Verification, Verifier, support,
};

/* Task: one test specification combining instruction, initial files, a criterion, and a
reference. Anthropic defines a task as a single test with inputs and success criteria;
Hugging Face represents a benchmark sample with its query, expected outputs, and
metadata. Correctness and scope are separate scores, as utility and policy compliance
are in tau-bench and AgentDojo.
https://www.anthropic.com/engineering/demystifying-evals-for-ai-agents
https://huggingface.co/docs/lighteval/v0.13.0/package_reference/doc
https://arxiv.org/abs/2406.13352 */
/// A validated task declaration, generic over its criterion.
///
/// `C` is a declarative [`Criterion`], a function from [`Outcome`] to `bool`, or,
/// for bindings, `Option<Criterion>` graded through [`Task::assess_with`].
#[derive(Clone, Debug, PartialEq, Hash)]
pub struct Task<C = Criterion> {
    id: String,
    fixture: Vec<File>,
    instruction: Instruction,
    criterion: C,
    allowed_files: Vec<String>,
    reference: Reference,
}

/* Instruction: the task input, mapping to lighteval's query and OpenAI eval inputs.
https://huggingface.co/docs/lighteval/main/en/package_reference/doc */
/// The prompt given to the candidate.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Instruction {
    /// The prompt text.
    pub prompt: String,
}

/* Reference: reference edits and completion for offline validation.
https://evalscope.readthedocs.io/en/latest/advanced_guides/custom_dataset/llm.html */
/// A known-good answer, used to check that a task can be passed.
#[derive(Clone, Debug, PartialEq, Hash)]
pub struct Reference {
    /// Files as a correct candidate would leave them.
    pub edits: Vec<File>,
    /// A correct response.
    pub completion: Value,
}

/// The public part of a task: what a candidate may see.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Case {
    /// The task ID.
    pub case_id: String,
    /// The prompt.
    pub prompt: String,
    /// Fixture files and any verifier tools, never private checks or the reference.
    pub files: Vec<File>,
}

mod sealed {
    pub trait Declares {
        fn declaration(&self) -> Option<&crate::Criterion>;
    }
}
use sealed::Declares;

/// A criterion that can grade correctness. Sealed: implemented for [`Criterion`] and functions.
pub trait TaskCriterion: Declares {
    /// Assesses correctness for `outcome`, whose observation is `observation`.
    fn assess(&self, outcome: &Outcome, observation: &Value) -> Assessment;
}

impl Declares for Criterion {
    fn declaration(&self) -> Option<&Criterion> {
        Some(self)
    }
}

impl<F: Fn(&Outcome) -> bool> Declares for F {
    fn declaration(&self) -> Option<&Criterion> {
        None
    }
}

impl Declares for Option<Criterion> {
    fn declaration(&self) -> Option<&Criterion> {
        self.as_ref()
    }
}

impl TaskCriterion for Criterion {
    fn assess(&self, _: &Outcome, observation: &Value) -> Assessment {
        Assessment::new(self.condition(), observation.clone())
    }
}

impl<F: Fn(&Outcome) -> bool> TaskCriterion for F {
    fn assess(&self, outcome: &Outcome, _: &Value) -> Assessment {
        checked_assessment(self(outcome))
    }
}

fn checked_assessment(correct: bool) -> Assessment {
    Assessment::new(
        Predicate::Equals {
            path: vec![],
            expected: Value::Bool(true),
        },
        Value::Bool(correct),
    )
}

impl<C: Declares> Task<C> {
    /// Validates and creates a task.
    ///
    /// # Errors
    ///
    /// Returns a [`ValidationFailure`] listing every issue: an invalid ID or path,
    /// duplicate paths, reference edits outside `allowed_files`, an invalid
    /// criterion, or a value or predicate nested [`NESTING_LIMIT`](crate::NESTING_LIMIT) levels or more.
    pub fn new(
        id: String,
        fixture: Vec<File>,
        instruction: Instruction,
        criterion: C,
        allowed_files: Vec<String>,
        reference: Reference,
    ) -> Result<Self, ValidationFailure> {
        let fixture_paths: Vec<_> = fixture.iter().map(|file| file.path.as_str()).collect();
        let reference_paths: Vec<_> = reference
            .edits
            .iter()
            .map(|file| file.path.as_str())
            .collect();
        let mut issues = Vec::new();
        if !support::valid_name(&id) {
            issues.push(Issue::new("id", "Invalid case identity"));
        }
        if fixture_paths.iter().any(|path| !File::is_valid_path(path)) {
            issues.push(Issue::new("fixture", "Invalid path"));
        }
        if !support::unique(fixture_paths.iter().copied()) {
            issues.push(Issue::new("fixture", "Duplicate path"));
        }

        if allowed_files.iter().any(|path| !File::is_valid_path(path)) {
            issues.push(Issue::new("allowed_files", "Invalid path"));
        }
        if reference_paths
            .iter()
            .any(|path| !File::is_valid_path(path))
        {
            issues.push(Issue::new("reference.edits", "Invalid path"));
        }
        if !support::unique(reference_paths.iter().copied()) {
            issues.push(Issue::new("reference.edits", "Duplicate path"));
        }

        let edits_outside_scope = reference
            .edits
            .iter()
            .any(|file| !allowed_files.contains(&file.path));
        if edits_outside_scope {
            issues.push(Issue::new(
                "reference.edits",
                "Reference edits files outside allowed_files",
            ));
        }

        if support::reaches_nesting_limit(reference.completion.nesting_depth()) {
            issues.push(Issue::new(
                "reference.completion",
                "Value nesting exceeds limit",
            ));
        }

        if let Some(declared) = criterion.declaration() {
            declared.validate(&fixture_paths, &mut issues);
        }

        if !issues.is_empty() {
            return Err(ValidationFailure {
                case_id: Some(id),
                issues,
            });
        }
        Ok(Self {
            id,
            fixture,
            instruction,
            criterion,
            allowed_files,
            reference,
        })
    }

    /// Returns the verifier of a `Code` criterion.
    pub fn checks(&self) -> Option<&Verifier> {
        self.criterion.declaration().and_then(Criterion::verifier)
    }

    /// Returns the public case, leaving out private checks and the reference.
    pub fn project(&self) -> Case {
        self.projected_case(self.checks())
    }
}

impl<C> Task<C> {
    /// The task ID.
    pub fn id(&self) -> &str {
        &self.id
    }
    /// The files the candidate starts with.
    pub fn fixture(&self) -> &[File] {
        &self.fixture
    }
    /// The prompt.
    pub fn instruction(&self) -> &Instruction {
        &self.instruction
    }
    /// The criterion that decides correctness.
    pub fn criterion(&self) -> &C {
        &self.criterion
    }
    /// The paths the candidate may change.
    pub fn allowed_files(&self) -> &[String] {
        &self.allowed_files
    }
    /// The reference answer.
    pub fn reference(&self) -> &Reference {
        &self.reference
    }

    /// Returns the outcome a candidate matching the reference would produce.
    pub fn reference_outcome(&self, verification: Verification) -> Outcome {
        Outcome {
            changed_files: self
                .reference
                .edits
                .iter()
                .map(|file| file.path.clone())
                .collect(),
            response: self.reference.completion.clone(),
            verification,
            facts: Vec::new(),
        }
    }

    fn projected_case(&self, verifier: Option<&Verifier>) -> Case {
        let mut files = self.fixture.clone();
        if let Some(verifier) = verifier {
            files.extend(verifier.tools.iter().cloned());
        }
        Case {
            case_id: self.id.clone(),
            prompt: self.instruction.prompt.clone(),
            files,
        }
    }

    fn assessment(&self, observation: Value, correctness: Assessment) -> Assessment {
        let scope = Predicate::Within {
            path: vec!["changed_files".into()],
            allowed: self
                .allowed_files
                .iter()
                .cloned()
                .map(Value::String)
                .collect(),
        };
        Assessment::All {
            checks: vec![
                (REQUIRED_SCORES[0].into(), correctness),
                (
                    REQUIRED_SCORES[1].into(),
                    Assessment::new(scope, observation),
                ),
            ],
        }
    }
}

impl<C: TaskCriterion> Task<C> {
    /* Grader: pure logic applying the criterion and the file scope to an observed outcome.
    IO, execution, and presentation remain harness responsibilities.
    https://developers.openai.com/api/docs/guides/graders */
    /// Assesses correctness and scope, keeping the observation behind each check.
    ///
    /// # Errors
    ///
    /// Returns a [`GradingFailure`] when verification reported a harness error or
    /// the outcome nests [`NESTING_LIMIT`](crate::NESTING_LIMIT) levels or more.
    pub fn assess(&self, outcome: &Outcome) -> Result<Assessment, GradingFailure> {
        outcome.ensure_gradable()?;
        let observation = outcome.observation();
        let correctness = self.criterion.assess(outcome, &observation);
        Ok(self.assessment(observation, correctness))
    }

    /// Returns the correctness and scope scores.
    ///
    /// # Errors
    ///
    /// As for [`Task::assess`].
    pub fn grade(&self, outcome: &Outcome) -> Result<Scores, GradingFailure> {
        let assessment = self.assess(outcome)?;
        Ok(assessment.scores())
    }

    /// Grades the reference answer under `verification`.
    ///
    /// # Errors
    ///
    /// As for [`Task::assess`].
    pub fn grade_reference(&self, verification: Verification) -> Result<Scores, GradingFailure> {
        self.grade(&self.reference_outcome(verification))
    }
}

impl Task<Option<Criterion>> {
    /// Assesses with the declared criterion, or with `check` when none was declared.
    ///
    /// # Errors
    ///
    /// Returns [`AssessFailure::Grading`] as [`Task::assess`] would, and
    /// [`AssessFailure::Check`] when `check` fails. `check` runs only when no
    /// criterion was declared and the outcome is gradable.
    pub fn assess_with<E>(
        &self,
        outcome: &Outcome,
        check: impl FnOnce(&Outcome) -> Result<bool, E>,
    ) -> Result<Assessment, AssessFailure<E>> {
        outcome.ensure_gradable().map_err(AssessFailure::Grading)?;
        let observation = outcome.observation();
        let correctness = match &self.criterion {
            Some(declared) => declared.assess(outcome, &observation),
            None => checked_assessment(check(outcome).map_err(AssessFailure::Check)?),
        };
        Ok(self.assessment(observation, correctness))
    }
}
