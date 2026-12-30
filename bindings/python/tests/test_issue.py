import pytest

import genius_bench as k
from contracts import ValueObjectContract
from factories import invalid_task_error


def build_issue():
    return invalid_task_error().issues[0]


class TestIssueIsAValueObject(ValueObjectContract):
    attribute = "field"

    def build(self):
        return build_issue()


class TestNew:
    def test_cannot_be_called(self):
        with pytest.raises(TypeError):
            k.Issue()


class TestFields:
    def test_names_the_field(self):
        assert build_issue().field == "id"

    def test_describes_the_problem(self):
        assert build_issue().message == "Invalid case identity"


class TestToPython:
    def test_returns_every_field(self):
        assert build_issue().to_python() == {
            "field": "id",
            "message": "Invalid case identity",
        }
