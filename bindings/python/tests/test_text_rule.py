from contracts import ValueObjectContract
from factories import build_text_rule


class TestTextRuleIsAValueObject(ValueObjectContract):
    attribute = "field"

    def build(self):
        return build_text_rule()


class TestNew:
    def test_exposes_the_field(self):
        assert build_text_rule().field == "reason"

    def test_exposes_the_bounds(self):
        rule = build_text_rule(min_words=2, max_words=3)
        assert (rule.min_words, rule.max_words) == (2, 3)


class TestToPython:
    def test_returns_every_field(self):
        assert build_text_rule().to_python() == {
            "field": "reason",
            "min_words": 1,
            "max_words": 5,
        }
