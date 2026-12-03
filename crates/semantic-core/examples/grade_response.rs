use genius_bench_kernel::{Instruction, Outcome, Reference, Task, Verification};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let task = Task::new(
        "response-only".into(),
        vec![],
        Instruction {
            prompt: "Reply ready without editing files.".into(),
        },
        |outcome: &Outcome| outcome.response == "ready",
        vec![],
        Reference {
            edits: vec![],
            completion: "ready".into(),
        },
    )?;
    let outcome = Outcome {
        changed_files: vec!["extra.txt".into()],
        verification: Verification::Unchecked,
        response: "ready".into(),
        facts: vec![],
    };
    for (name, passed) in task.grade(&outcome)? {
        println!("{name} {passed}");
    }
    Ok(())
}
