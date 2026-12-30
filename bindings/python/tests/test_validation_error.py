import genius_bench as k
from factories import build_file, build_verifier, invalid_task_error


def test_is_a_value_error():
    assert issubclass(k.ValidationError, ValueError)


def test_keeps_the_case_id():
    assert invalid_task_error().case_id == "bad id"


def test_formats_the_message_from_the_issues():
    assert str(invalid_task_error()) == 'case "bad id": id: Invalid case identity'


def test_returns_issues_as_a_tuple():
    assert isinstance(invalid_task_error().issues, tuple)


def test_keeps_every_issue_in_order():
    verifier = build_verifier(
        inputs=[], files=[], tools=[], command=[], timeout_seconds=0
    )
    error = invalid_task_error(
        fixture=[build_file(path="../bad")],
        criterion=k.Criterion.Code(verifier=verifier),
    )
    assert [issue.field for issue in error.issues] == [
        "id",
        "fixture",
        "verifier.inputs",
        "verifier.command",
        "verifier.timeout_seconds",
    ]
