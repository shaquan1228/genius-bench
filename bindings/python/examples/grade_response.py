from kernel import (
    Instruction,
    Outcome,
    Reference,
    LocalTask,
    Verification,
)


task = LocalTask(
    id="response-only",
    fixture=[],
    instruction=Instruction(prompt="Reply ready without editing files."),
    check=lambda outcome: outcome.response == "ready",
    allowed_files=[],
    reference=Reference(edits=[], completion="ready"),
)
outcome = Outcome(
    changed_files=["extra.txt"],
    verification=Verification.Unchecked(),
    response="ready",
    facts=[],
)
for name, passed in task.grade(outcome=outcome):
    print(name, str(passed).lower())
