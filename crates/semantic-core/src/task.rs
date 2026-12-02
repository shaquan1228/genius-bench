use crate::{
    Assessment, Criterion, File, GradingFailure, Issue, Outcome, Predicate, REQUIRED_SCORES,
    Scores, ValidationFailure, Value, Verification, Verifier, support,
};

/* Task: one test specification combining instruction, initial files, a criterion, and a
reference. Anthropic defines a task as a single test with inputs and success criteria;
Hugging Face represents a benchmark sample with its query, expected outputs, and
metadata. Correctness and scope are separate scores, as utility and policy compliance
are in tau-bench and AgentDojo.
https://www.anthropic.com/engineering/demystifying-evals-for-ai-agents
https://huggingface.co/docs/lighteval/v0.13.0/package_reference/doc
https://arxiv.org/abs/2406.13352 */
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
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Instruction {
    pub prompt: String,
}

/* Reference: reference edits and completion for offline validation.
https://evalscope.readthedocs.io/en/latest/advanced_guides/custom_dataset/llm.html */
#[derive(Clone, Debug, PartialEq, Hash)]
pub struct Reference {
    pub edits: Vec<File>,
    pub completion: Value,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Case {
    pub case_id: String,
    pub prompt: String,
    pub files: Vec<File>,
}

mod sealed {
    pub trait Sealed {}
}

pub trait TaskCriterion: sealed::Sealed {
    fn declaration(&self) -> Option<&Criterion>;
    fn assess(&self, outcome: &Outcome, observation: &Value) -> Assessment;
}

impl sealed::Sealed for Criterion {}
impl<F: Fn(&Outcome) -> bool> sealed::Sealed for F {}

impl TaskCriterion for Criterion {
    fn declaration(&self) -> Option<&Criterion> {
        Some(self)
    }
    fn assess(&self, _: &Outcome, observation: &Value) -> Assessment {
        Assessment::new(self.condition(), observation.clone())
    }
}

impl<F: Fn(&Outcome) -> bool> TaskCriterion for F {
    fn declaration(&self) -> Option<&Criterion> {
        None
    }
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

impl<C> Task<C> {
    fn build(
        id: String,
        fixture: Vec<File>,
        instruction: Instruction,
        criterion: C,
        allowed_files: Vec<String>,
        reference: Reference,
        declaration: impl FnOnce(&C) -> Option<&Criterion>,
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

        if let Some(declared) = declaration(&criterion) {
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

    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn fixture(&self) -> &[File] {
        &self.fixture
    }
    pub fn instruction(&self) -> &Instruction {
        &self.instruction
    }
    pub fn criterion(&self) -> &C {
        &self.criterion
    }
    pub fn allowed_files(&self) -> &[String] {
        &self.allowed_files
    }
    pub fn reference(&self) -> &Reference {
        &self.reference
    }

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
    pub fn new(
        id: String,
        fixture: Vec<File>,
        instruction: Instruction,
        criterion: C,
        allowed_files: Vec<String>,
        reference: Reference,
    ) -> Result<Self, ValidationFailure> {
        Self::build(
            id,
            fixture,
            instruction,
            criterion,
            allowed_files,
            reference,
            TaskCriterion::declaration,
        )
    }

    pub fn checks(&self) -> Option<&Verifier> {
        self.criterion.declaration().and_then(Criterion::verifier)
    }

    pub fn project(&self) -> Case {
        self.projected_case(self.checks())
    }

    /* Grader: pure logic applying the criterion and the file scope to an observed outcome.
    IO, execution, and presentation remain harness responsibilities.
    https://developers.openai.com/api/docs/guides/graders */
    pub fn assess(&self, outcome: &Outcome) -> Result<Assessment, GradingFailure> {
        outcome.ensure_gradable()?;
        let observation = outcome.observation();
        let correctness = self.criterion.assess(outcome, &observation);
        Ok(self.assessment(observation, correctness))
    }

    pub fn grade(&self, outcome: &Outcome) -> Result<Scores, GradingFailure> {
        let assessment = self.assess(outcome)?;
        Ok(assessment.scores())
    }

    pub fn grade_reference(&self, verification: Verification) -> Result<Scores, GradingFailure> {
        self.grade(&self.reference_outcome(verification))
    }
}

impl Task<Option<Criterion>> {
    pub fn from_host(
        id: String,
        fixture: Vec<File>,
        instruction: Instruction,
        criterion: Option<Criterion>,
        allowed_files: Vec<String>,
        reference: Reference,
    ) -> Result<Self, ValidationFailure> {
        Self::build(
            id,
            fixture,
            instruction,
            criterion,
            allowed_files,
            reference,
            Option::as_ref,
        )
    }

    pub fn checks(&self) -> Option<&Verifier> {
        self.criterion.as_ref().and_then(Criterion::verifier)
    }

    pub fn project(&self) -> Case {
        self.projected_case(self.checks())
    }

    pub fn assess_with_result(
        &self,
        outcome: &Outcome,
        correct: bool,
    ) -> Result<Assessment, GradingFailure> {
        outcome.ensure_gradable()?;
        let observation = outcome.observation();
        let correctness = match &self.criterion {
            Some(declared) => declared.assess(outcome, &observation),
            None => checked_assessment(correct),
        };
        Ok(self.assessment(observation, correctness))
    }
}
