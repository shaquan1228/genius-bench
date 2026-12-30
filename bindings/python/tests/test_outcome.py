import pytest

import genius_bench as k
from contracts import UNSUPPORTED, ValueObjectContract
from factories import build_outcome, kernel, nest


class TestOutcomeIsAValueObject(ValueObjectContract):
    attribute = "response"

    def build(self):
        return build_outcome(response=1, facts=[("state", True)])


class TestNew:
    def test_returns_changed_files_as_a_tuple(self):
        assert build_outcome(changed_files=["a.txt"]).changed_files == ("a.txt",)

    @pytest.mark.parametrize(
        "verification",
        [
            k.Verification.Unchecked(),
            k.Verification.Passed(),
            k.Verification.Failed(),
            k.Verification.InvalidSubmission(),
            k.Verification.TimedOut(),
            k.Verification.HarnessError(detail="worker missing"),
        ],
        ids=lambda verification: verification.status,
    )
    def test_keeps_the_verification(self, verification):
        assert build_outcome(verification=verification).verification == verification

    @pytest.mark.parametrize("given", [{"answer": 42}, kernel({"answer": 42})])
    def test_accepts_native_and_kernel_responses(self, given):
        assert build_outcome(response=given).response == kernel({"answer": 42})

    @pytest.mark.parametrize("given", [{"answer": 42}, kernel({"answer": 42})])
    def test_accepts_native_and_kernel_facts(self, given):
        facts = build_outcome(facts=[("state", given)]).facts
        assert facts == (("state", kernel({"answer": 42})),)

    @pytest.mark.parametrize(("value", "error"), UNSUPPORTED)
    def test_rejects_an_unsupported_response(self, value, error):
        with pytest.raises(error):
            build_outcome(response=value)

    @pytest.mark.parametrize(("value", "error"), UNSUPPORTED)
    def test_rejects_an_unsupported_fact(self, value, error):
        with pytest.raises(error):
            build_outcome(facts=[("state", value)])


class TestNesting:
    def observation(self):
        deepest = nest(kernel(None), 255)
        return build_outcome(response=deepest, facts=[("fact", deepest)]).observation()

    def test_accepts_a_response_and_fact_at_the_limit(self):
        assert isinstance(self.observation(), k.Value.Record)

    def test_rejects_its_own_observation_as_a_response(self):
        with pytest.raises(ValueError, match="nesting"):
            build_outcome(response=self.observation())

    def test_rejects_its_own_observation_as_a_fact(self):
        with pytest.raises(ValueError, match="nesting"):
            build_outcome(facts=[("fact", self.observation())])

    def test_bounds_a_value_that_contains_the_observation(self):
        with pytest.raises(ValueError, match="nesting"):
            kernel([self.observation()])


class TestToPython:
    def test_returns_every_field(self):
        outcome = build_outcome(
            changed_files=["a.txt"], response={"answer": 42}, facts=[("trace", [])]
        )
        assert outcome.to_python() == {
            "changed_files": ["a.txt"],
            "verification": {"kind": "unchecked"},
            "response": {"answer": 42},
            "facts": [["trace", []]],
        }
