from genius_bench import (
    Instruction,
    Outcome,
    Reference,
    Task,
    Verification,
)


task = Task(
    id="response-only",
    fixture=[],
    instruction=Instruction(prompt="Reply ready without editing files."),
    criterion=lambda outcome: outcome.response == "ready",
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
