import json
import os
from pathlib import Path

import pytest

import genius_bench as k

DIRECTORY = Path(os.environ["CONFORMANCE_CASES"])
CASES = [
    pytest.param(case, id=case["name"])
    for name in ("basic.json", "full.json")
    for case in json.loads((DIRECTORY / name).read_text(encoding="utf-8"))
]


def files(pairs):
    return [k.SourceFile(path=path, contents=contents) for path, contents in pairs]


def predicate(node):
    ((name, fields),) = node.items()
    if "checks" in fields:
        fields = {
            "checks": [(key, predicate(check)) for key, check in fields["checks"]]
        }
    elif "check" in fields:
        fields = {"check": predicate(fields["check"])}
    return getattr(k.Predicate, name)(**fields)


def criterion(node):
    ((name, fields),) = node.items()
    if name == "State":
        return k.Criterion.State(predicate=predicate(fields["predicate"]))
    if name == "Answer":
        rubric = fields["rubric"]
        rule = rubric["text_rule"]
        return k.Criterion.Answer(
            rubric=k.Rubric(
                expected=[(field, value) for field, value in rubric["expected"]],
                text_rule=rule and k.TextRule(**rule),
            )
        )
    verifier = fields["verifier"]
    return k.Criterion.Code(
        verifier=k.Verifier(
            **{
                **verifier,
                "files": files(verifier["files"]),
                "tools": files(verifier["tools"]),
            }
        )
    )


def verification(node):
    if isinstance(node, dict):
        return k.Verification.HarnessError(detail=node["HarnessError"])
    return getattr(k.Verification, node)()


def result(case):
    task = case["task"]
    reference = task["reference"]
    try:
        task = k.Task(
            id=task["id"],
            fixture=files(task["fixture"]),
            instruction=k.Instruction(prompt="observe"),
            criterion=criterion(task["criterion"]),
            allowed_files=task["allowed_files"],
            reference=k.Reference(
                edits=files(reference["edits"]), completion=reference["completion"]
            ),
        )
    except k.ValidationError as error:
        return {"issues": [[issue.field, issue.message] for issue in error.issues]}
    outcome = case["outcome"]
    try:
        scores = task.grade(
            outcome=k.Outcome(
                changed_files=outcome["changed_files"],
                verification=verification(outcome["verification"]),
                response=outcome["response"],
                facts=[(name, value) for name, value in outcome["facts"]],
            )
        )
    except k.GradingError as error:
        return {"harness_error": error.detail}
    return {"scores": [list(score) for score in scores]}


@pytest.mark.parametrize("case", CASES)
def test_binding_matches_the_core(case):
    assert result(case) == case["expect"]
