import pytest

from contracts import UNSUPPORTED, ValueObjectContract
from factories import build_file, build_reference, kernel


class TestReferenceIsAValueObject(ValueObjectContract):
    attribute = "completion"

    def build(self):
        return build_reference(edits=[build_file()])


class TestNew:
    def test_returns_edits_as_a_tuple(self):
        assert build_reference(edits=[build_file()]).edits == (build_file(),)

    @pytest.mark.parametrize("given", ["done", kernel("done")])
    def test_accepts_native_and_kernel_completions(self, given):
        assert build_reference(completion=given).completion == kernel("done")

    @pytest.mark.parametrize(("value", "error"), UNSUPPORTED)
    def test_rejects_an_unsupported_completion(self, value, error):
        with pytest.raises(error):
            build_reference(completion=value)


class TestToPython:
    def test_returns_every_field(self):
        assert build_reference(edits=[build_file()]).to_python() == {
            "edits": [{"path": "a.txt", "contents": "data"}],
            "completion": {"answer": 42},
        }
