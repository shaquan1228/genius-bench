import gc
import json
import weakref

import pytest

import genius_bench as k
from contracts import GRADED, INCORRECT, PRESENT, ValueObjectContract
from factories import (
    build_file,
    build_outcome,
    build_reference,
    build_rubric,
    build_state,
    build_task,
    build_verifier,
    kernel,
    nest,
)


def answers_42(outcome):
    return outcome.response.pop("answer") == 42 and not outcome.facts


def fail(_):
    raise RuntimeError("callback failed")


class TestTaskIsAValueObject(ValueObjectContract):
    attribute = "id"

    def build(self):
        return build_task()

    def test_differs_from_its_case(self):
        assert build_task() != build_task().project()

    def test_equals_a_task_rebuilt_from_its_fields(self):
        task = build_task()
        rebuilt = k.Task(
            id=task.id,
            fixture=task.fixture,
            instruction=task.instruction,
            criterion=task.criterion,
            allowed_files=task.allowed_files,
            reference=task.reference,
        )
        assert rebuilt == task


class TestNew:
    @pytest.mark.parametrize(
        ("name", "expected"),
        [
            ("id", "state"),
            ("instruction", k.Instruction(prompt="observe")),
            ("reference", build_reference()),
        ],
    )
    def test_exposes_the_declaration(self, name, expected):
        assert getattr(build_task(), name) == expected

    @pytest.mark.parametrize(
        "criterion",
        [
            k.Criterion.Code(verifier=build_verifier()),
            k.Criterion.Answer(rubric=build_rubric()),
            build_state(),
        ],
        ids=["Code", "Answer", "State"],
    )
    def test_keeps_the_criterion(self, criterion):
        task = build_task(fixture=[build_file()], criterion=criterion)
        assert task.criterion is criterion

    def test_snapshots_the_allowed_files(self):
        paths = ["a.txt"]
        task = build_task(allowed_files=paths)
        paths.append("other")
        assert task.allowed_files == ("a.txt",)

    def test_snapshots_the_fixture(self):
        fixture = [build_file()]
        task = build_task(fixture=fixture)
        fixture.clear()
        assert task.fixture == (build_file(),)

    def test_cannot_be_subclassed(self):
        with pytest.raises(TypeError, match="base type"):
            type("Subclass", (k.Task,), {})


class TestNewWithAnInvalidDeclaration:
    def test_raises_validation_error(self):
        with pytest.raises(k.ValidationError):
            build_task(id="")

    @pytest.mark.parametrize("criterion", [42, None, k.Criterion.State])
    def test_rejects_a_criterion_that_cannot_grade(self, criterion):
        with pytest.raises(TypeError, match="callable"):
            build_task(criterion=criterion)

    def test_rejects_a_predicate_nested_past_the_limit(self):
        deep = nest(PRESENT, 255, lambda inner: k.Predicate.Not(check=inner))
        with pytest.raises(k.ValidationError, match="predicate: .*nesting"):
            build_task(criterion=build_state(deep))

    def test_rejects_a_completion_nested_past_the_limit(self):
        completion = nest(kernel(None), 256)
        with pytest.raises(k.ValidationError, match="reference.completion: .*nesting"):
            build_task(reference=build_reference(completion=completion))


class TestChecks:
    def test_returns_the_verifier_of_a_code_criterion(self):
        criterion = k.Criterion.Code(verifier=build_verifier())
        task = build_task(fixture=[build_file()], criterion=criterion)
        assert task.checks() == build_verifier()

    @pytest.mark.parametrize("criterion", [build_state(), answers_42])
    def test_returns_none_for_other_criteria(self, criterion):
        assert build_task(criterion=criterion).checks() is None


class TestProject:
    def test_returns_the_case(self):
        assert isinstance(build_task().project(), k.Case)

    def test_keeps_the_tools_the_verifier_had_at_construction(self):
        tools = [build_file(path="tool")]
        criterion = k.Criterion.Code(verifier=build_verifier(tools=tools))
        task = build_task(fixture=[build_file()], criterion=criterion)
        tools.clear()
        assert [file.path for file in task.project().files] == ["a.txt", "tool"]


class TestAssess:
    def test_passes_a_matching_response(self):
        outcome = build_outcome(response={"answer": 42})
        assert build_task().assess(outcome=outcome).passed()

    def test_separates_correctness_from_scope(self):
        assessment = build_task().assess(outcome=build_outcome())
        assert [name for name, _ in assessment.checks] == ["correctness", "scope"]

    def test_requires_the_outcome_keyword(self):
        with pytest.raises(TypeError):
            build_task().assess(build_outcome())


class TestGrade:
    def test_scores_correctness_and_scope(self):
        outcome = build_outcome(response={"answer": 42})
        assert build_task().grade(outcome=outcome) == GRADED

    def test_reads_the_response_over_a_fact_with_its_name(self):
        outcome = build_outcome(response={"answer": 42}, facts=[("response", None)])
        assert build_task().grade(outcome=outcome) == GRADED

    @pytest.mark.parametrize(
        "verification",
        [
            k.Verification.Failed(),
            k.Verification.TimedOut(),
            k.Verification.InvalidSubmission(),
        ],
        ids=lambda verification: verification.status,
    )
    def test_scores_an_unsuccessful_verification(self, verification):
        outcome = build_outcome(verification=verification)
        assert build_task().grade(outcome=outcome) == INCORRECT

    def test_raises_grading_error_when_the_harness_failed(self):
        verification = k.Verification.HarnessError(detail="worker missing")
        with pytest.raises(k.GradingError):
            build_task().grade(outcome=build_outcome(verification=verification))

    def test_requires_the_outcome_keyword(self):
        with pytest.raises(TypeError):
            build_task().grade(build_outcome())


class TestGradeReference:
    @pytest.fixture
    def task(self):
        checks = [
            ("verification", ["verification"], "passed"),
            ("edits", ["changed_files"], ["solution.py"]),
        ]
        predicate = k.Predicate.All(
            checks=[
                (name, k.Predicate.Equals(path=path, expected=expected))
                for name, path, expected in checks
            ]
        )
        return build_task(
            criterion=build_state(predicate),
            allowed_files=["solution.py"],
            reference=build_reference(edits=[build_file(path="solution.py")]),
        )

    def test_grades_the_stored_completion(self):
        verification = k.Verification.Unchecked()
        assert build_task().grade_reference(verification=verification) == GRADED

    @pytest.mark.parametrize(
        ("verification", "scores"),
        [(k.Verification.Passed(), GRADED), (k.Verification.Failed(), INCORRECT)],
        ids=["passed", "failed"],
    )
    def test_grades_the_stored_edits_and_verification(self, task, verification, scores):
        assert task.grade_reference(verification=verification) == scores

    def test_raises_grading_error_when_the_harness_failed(self, task):
        verification = k.Verification.HarnessError(detail="worker missing")
        with pytest.raises(k.GradingError, match="worker missing"):
            task.grade_reference(verification=verification)

    def test_requires_the_verification_keyword(self, task):
        with pytest.raises(TypeError):
            task.grade_reference(k.Verification.Unchecked())


class TestToPython:
    def test_returns_every_field(self):
        assert build_task().to_python() == {
            "id": "state",
            "fixture": [],
            "instruction": {"prompt": "observe"},
            "criterion": {
                "kind": "state",
                "predicate": {
                    "kind": "equals",
                    "path": ["response", "answer"],
                    "expected": 42,
                },
            },
            "allowed_files": [],
            "reference": {"edits": [], "completion": {"answer": 42}},
        }

    def test_returns_data_json_can_encode(self):
        plain = build_task().to_python()
        assert json.loads(json.dumps(plain)) == plain


class TestWithACheckFunction:
    def test_exposes_the_check(self):
        assert build_task(criterion=answers_42).criterion is answers_42

    def test_equals_itself(self):
        task = build_task(criterion=answers_42)
        assert task == task

    def test_differs_from_a_twin(self):
        assert build_task(criterion=answers_42) != build_task(criterion=answers_42)

    def test_is_one_key_in_a_set(self):
        task = build_task(criterion=answers_42)
        assert len({task, task, build_task(criterion=answers_42)}) == 2

    def test_cannot_be_converted_to_plain_data(self):
        with pytest.raises(TypeError, match="cannot be serialized"):
            build_task(criterion=answers_42).to_python()

    def test_grades_correctness_and_scope_separately(self):
        outcome = build_outcome(changed_files=["extra"], response={"answer": 42})
        scores = build_task(criterion=answers_42).grade(outcome=outcome)
        assert scores == (("correctness", True), ("scope", False))

    def test_scores_a_rejected_response(self):
        outcome = build_outcome(response={"answer": "wrong"})
        assert build_task(criterion=answers_42).grade(outcome=outcome) == INCORRECT

    def test_keeps_the_outcome_when_the_check_changes_its_copy(self):
        outcome = build_outcome(response={"answer": 42})
        build_task(criterion=answers_42).grade(outcome=outcome)
        assert outcome.response == kernel({"answer": 42})

    def test_grades_the_reference(self):
        task = build_task(criterion=answers_42)
        assert task.grade_reference(verification=k.Verification.Unchecked()) == GRADED

    def test_propagates_an_exception(self):
        with pytest.raises(RuntimeError, match="callback failed"):
            build_task(criterion=fail).grade(outcome=build_outcome())

    def test_reports_a_harness_failure_before_running_the_check(self):
        verification = k.Verification.HarnessError(detail="worker")
        with pytest.raises(k.GradingError, match="worker"):
            build_task(criterion=fail).grade_reference(verification=verification)

    def test_requires_a_bool_result(self):
        with pytest.raises(TypeError, match="bool"):
            build_task(criterion=lambda _: 1).grade(outcome=build_outcome())

    def test_releases_a_check_that_refers_to_its_task(self):
        class Check:
            def __call__(self, outcome):
                return True

        check = Check()
        check.task = build_task(criterion=check)
        alive = weakref.ref(check)
        del check
        gc.collect()
        assert alive() is None
