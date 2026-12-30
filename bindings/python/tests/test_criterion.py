import pytest

import genius_bench as k
from contracts import PRESENT, SumTypeContract, ValueObjectContract
from factories import build_rubric, build_state, build_text_rule, build_verifier


class TestCriterionIsAValueObject(ValueObjectContract):
    attribute = "rubric"

    def build(self):
        return k.Criterion.Answer(rubric=build_rubric())


class TestCriterionVariants(SumTypeContract):
    base = k.Criterion
    names = {"Code", "Answer", "State"}


class TestCode:
    def test_matches_its_verifier(self):
        match k.Criterion.Code(verifier=build_verifier()):
            case k.Criterion.Code(verifier):
                assert verifier == build_verifier()
            case _:
                pytest.fail("The variant did not match")

    def test_conditions_on_a_passed_verification(self):
        condition = k.Criterion.Code(verifier=build_verifier()).condition()
        assert condition == k.Predicate.Equals(path=["verification"], expected="passed")

    def test_converts_to_its_kind_and_verifier(self):
        assert k.Criterion.Code(verifier=build_verifier()).to_python() == {
            "kind": "code",
            "verifier": build_verifier().to_python(),
        }


class TestAnswer:
    def test_matches_its_rubric(self):
        match k.Criterion.Answer(rubric=build_rubric()):
            case k.Criterion.Answer(rubric):
                assert rubric == build_rubric()
            case _:
                pytest.fail("The variant did not match")

    def test_conditions_on_the_response_fields_and_text_rule(self):
        rubric = build_rubric(text_rule=build_text_rule())
        condition = k.Criterion.Answer(rubric=rubric).condition()
        assert [name for name, _ in condition.checks] == ["response", "answer", "text"]

    def test_converts_to_its_kind_and_rubric(self):
        assert k.Criterion.Answer(rubric=build_rubric()).to_python() == {
            "kind": "answer",
            "rubric": build_rubric().to_python(),
        }


class TestState:
    def test_matches_its_predicate(self):
        match build_state(PRESENT):
            case k.Criterion.State(predicate):
                assert predicate == PRESENT
            case _:
                pytest.fail("The variant did not match")

    def test_conditions_on_the_predicate(self):
        assert build_state(PRESENT).condition() == PRESENT

    def test_compares_its_predicate(self):
        assert build_state(PRESENT) != build_state(k.Predicate.Present(path=["b"]))

    def test_converts_to_its_kind_and_predicate(self):
        assert build_state(PRESENT).to_python() == {
            "kind": "state",
            "predicate": {"kind": "present", "path": []},
        }


@pytest.mark.parametrize(
    ("criterion", "absent"),
    [
        (k.Criterion.Code(verifier=build_verifier()), ["rubric", "predicate"]),
        (k.Criterion.Answer(rubric=build_rubric()), ["verifier", "predicate"]),
        (build_state(), ["verifier", "rubric"]),
    ],
    ids=["Code", "Answer", "State"],
)
def test_variants_expose_only_their_own_field(criterion, absent):
    assert [name for name in absent if hasattr(criterion, name)] == []
