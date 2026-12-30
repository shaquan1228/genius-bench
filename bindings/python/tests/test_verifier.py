from contracts import ValueObjectContract
from factories import build_verifier


class TestVerifierIsAValueObject(ValueObjectContract):
    attribute = "stdin"

    def build(self):
        return build_verifier()


class TestNew:
    def test_returns_inputs_as_a_tuple(self):
        assert build_verifier().inputs == ("a.txt",)

    def test_exposes_private_files(self):
        assert [file.path for file in build_verifier().files] == ["private"]

    def test_exposes_public_tools(self):
        assert [file.path for file in build_verifier().tools] == ["tool"]

    def test_returns_the_command_as_a_tuple(self):
        assert build_verifier().command == ("check",)

    def test_exposes_standard_input(self):
        assert build_verifier().stdin == "secret"

    def test_exposes_the_timeout(self):
        assert build_verifier(timeout_seconds=3).timeout_seconds == 3


class TestToPython:
    def test_returns_every_field(self):
        assert build_verifier().to_python() == {
            "inputs": ["a.txt"],
            "files": [{"path": "private", "contents": "secret"}],
            "tools": [{"path": "tool", "contents": "public"}],
            "command": ["check"],
            "stdin": "secret",
            "timeout_seconds": 1,
        }
