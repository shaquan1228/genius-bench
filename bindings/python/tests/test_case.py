import pytest

import genius_bench as k
from contracts import ValueObjectContract
from factories import build_file, build_task, build_verifier


def build_case():
    return build_task(
        fixture=[build_file()],
        criterion=k.Criterion.Code(verifier=build_verifier()),
    ).project()


class TestCaseIsAValueObject(ValueObjectContract):
    attribute = "prompt"

    def build(self):
        return build_case()


class TestNew:
    def test_cannot_be_called(self):
        with pytest.raises(TypeError):
            k.Case()


class TestFields:
    def test_exposes_the_task_id(self):
        assert build_case().case_id == "state"

    def test_exposes_the_prompt(self):
        assert build_case().prompt == "observe"

    def test_exposes_the_fixture_and_public_tools(self):
        assert [file.path for file in build_case().files] == ["a.txt", "tool"]

    @pytest.mark.parametrize("name", ["reference", "checks", "skill"])
    def test_omits_private_fields(self, name):
        assert not hasattr(build_case(), name)


class TestToPython:
    def test_returns_every_field(self):
        assert build_case().to_python() == {
            "case_id": "state",
            "prompt": "observe",
            "files": [
                {"path": "a.txt", "contents": "data"},
                {"path": "tool", "contents": "public"},
            ],
        }
