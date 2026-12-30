import genius_bench as k


def kernel(value):
    return k.Value.from_python(value=value)


def nest(value, depth, wrap=lambda inner: kernel([inner])):
    for _ in range(depth):
        value = wrap(value)
    return value


def build_file(**fields):
    return k.SourceFile(**{"path": "a.txt", "contents": "data", **fields})


def build_verifier(**fields):
    defaults = {
        "inputs": ["a.txt"],
        "files": [build_file(path="private", contents="secret")],
        "tools": [build_file(path="tool", contents="public")],
        "command": ["check"],
        "stdin": "secret",
        "timeout_seconds": 1,
    }
    return k.Verifier(**{**defaults, **fields})


def build_text_rule(**fields):
    defaults = {"field": "reason", "min_words": 1, "max_words": 5}
    return k.TextRule(**{**defaults, **fields})


def build_rubric(**fields):
    defaults = {"expected": [("answer", 42)], "text_rule": None}
    return k.Rubric(**{**defaults, **fields})


def build_state(predicate=None):
    predicate = predicate or k.Predicate.Equals(
        path=["response", "answer"], expected=42
    )
    return k.Criterion.State(predicate=predicate)


def build_reference(**fields):
    return k.Reference(**{"edits": [], "completion": {"answer": 42}, **fields})


def build_task(**fields):
    defaults = {
        "id": "state",
        "fixture": [],
        "instruction": k.Instruction(prompt="observe"),
        "criterion": build_state(),
        "allowed_files": [],
        "reference": build_reference(),
    }
    return k.Task(**{**defaults, **fields})


def build_outcome(**fields):
    defaults = {
        "changed_files": [],
        "verification": k.Verification.Unchecked(),
        "response": None,
        "facts": [],
    }
    return k.Outcome(**{**defaults, **fields})


def invalid_task_error(**fields):
    try:
        build_task(**{"id": "bad id", **fields})
    except k.ValidationError as error:
        return error
    raise AssertionError("Expected an invalid task declaration")
