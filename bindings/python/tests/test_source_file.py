from contracts import ValueObjectContract
from factories import build_file


class TestSourceFileIsAValueObject(ValueObjectContract):
    attribute = "contents"

    def build(self):
        return build_file()


class TestNew:
    def test_exposes_the_path(self):
        assert build_file(path="b.txt").path == "b.txt"

    def test_exposes_the_contents(self):
        assert build_file(contents="new").contents == "new"


class TestToPython:
    def test_returns_every_field(self):
        assert build_file().to_python() == {"path": "a.txt", "contents": "data"}
