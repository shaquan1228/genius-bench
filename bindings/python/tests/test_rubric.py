import pytest

from contracts import UNSUPPORTED, ValueObjectContract
from factories import build_rubric, build_text_rule, kernel


class TestRubricIsAValueObject(ValueObjectContract):
    attribute = "expected"

    def build(self):
        return build_rubric()


class TestNew:
    @pytest.mark.parametrize("given", [{"x": 1}, kernel({"x": 1})])
    def test_accepts_native_and_kernel_expected_values(self, given):
        rubric = build_rubric(expected=[("answer", given)])
        assert rubric.expected == (("answer", kernel({"x": 1})),)

    @pytest.mark.parametrize(("value", "error"), UNSUPPORTED)
    def test_rejects_an_unsupported_expected_value(self, value, error):
        with pytest.raises(error):
            build_rubric(expected=[("answer", value)])

    def test_exposes_the_text_rule(self):
        rule = build_text_rule()
        assert build_rubric(text_rule=rule).text_rule == rule

    def test_allows_no_text_rule(self):
        assert build_rubric().text_rule is None


class TestToPython:
    def test_returns_every_field(self):
        assert build_rubric(text_rule=build_text_rule()).to_python() == {
            "expected": [["answer", 42]],
            "text_rule": {"field": "reason", "min_words": 1, "max_words": 5},
        }
