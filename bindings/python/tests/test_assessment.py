import pytest

import genius_bench as k
from contracts import PRESENT, UNSUPPORTED, SumTypeContract, ValueObjectContract
from factories import build_outcome, kernel, nest

CHECK = k.Predicate.Equals(path=["answer"], expected=42)
CONJUNCTION = k.Predicate.All(checks=[("answer", CHECK)])


class TestAssessmentIsAValueObject(ValueObjectContract):
    attribute = "observation"

    def build(self):
        return k.Assessment(predicate=PRESENT, observation=1)


class TestAssessmentVariants(SumTypeContract):
    base = k.Assessment
    names = {"Check", "All"}


class TestNewWithASinglePredicate:
    def build(self, observation):
        return k.Assessment(predicate=CHECK, observation=observation)

    def test_matches_the_predicate_and_observation(self):
        match self.build({"answer": 42}):
            case k.Assessment.Check(predicate, observation):
                assert (predicate, observation) == (CHECK, kernel({"answer": 42}))
            case _:
                pytest.fail("The variant did not match")

    @pytest.mark.parametrize("given", [{"answer": 42}, kernel({"answer": 42})])
    def test_accepts_native_and_kernel_observations(self, given):
        assert self.build(given).passed()

    @pytest.mark.parametrize(("value", "error"), UNSUPPORTED)
    def test_rejects_an_unsupported_observation(self, value, error):
        with pytest.raises(error):
            self.build(value)


class TestNewWithAConjunction:
    def build(self, answer):
        return k.Assessment(predicate=CONJUNCTION, observation={"answer": answer})

    def test_has_no_single_predicate(self):
        assert not hasattr(self.build(41), "predicate")

    def test_matches_its_named_checks(self):
        match self.build(41):
            case k.Assessment.All(checks):
                assert [(name, type(check)) for name, check in checks] == [
                    ("answer", k.Assessment.Check)
                ]
            case _:
                pytest.fail("The variant did not match")

    @pytest.mark.parametrize(("answer", "passed"), [(42, True), (41, False)])
    def test_passes_when_every_check_passes(self, answer, passed):
        assert self.build(answer).passed() is passed


class TestObserved:
    def test_returns_the_value_the_check_read(self):
        assessment = k.Assessment(predicate=CHECK, observation={"answer": 42})
        assert assessment.observed() == kernel(42)

    def test_returns_none_for_a_missing_path(self):
        assessment = k.Assessment(predicate=CHECK, observation={})
        assert assessment.observed() is None


class TestScores:
    def test_names_each_check(self):
        check = k.Assessment.Check(predicate=CHECK, observation=42)
        assert k.Assessment.All(checks=[("answer", check)]).scores() == (
            ("answer", False),
        )

    def test_reports_a_lone_check_as_passed(self):
        assessment = k.Assessment(predicate=CHECK, observation={"answer": 42})
        assert assessment.scores() == (("passed", True),)


class TestNesting:
    @pytest.mark.parametrize(
        "expose",
        [
            pytest.param(lambda built: built.observation, id="observation"),
            pytest.param(lambda built: built.observed(), id="observed"),
        ],
    )
    def test_bounds_a_value_that_contains_what_it_exposes(self, expose):
        observation = build_outcome(response=nest(kernel(None), 255)).observation()
        exposed = expose(k.Assessment(predicate=PRESENT, observation=observation))
        with pytest.raises(ValueError, match="nesting"):
            kernel([exposed])


class TestToPython:
    def test_converts_a_check(self):
        assessment = k.Assessment(predicate=PRESENT, observation=1)
        assert assessment.to_python() == {
            "kind": "check",
            "predicate": {"kind": "present", "path": []},
            "observation": 1,
        }

    def test_converts_a_conjunction(self):
        assessment = k.Assessment.All(checks=[])
        assert assessment.to_python() == {"kind": "all", "checks": []}
