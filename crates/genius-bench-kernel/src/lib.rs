//! Grades an observed outcome against a validated task declaration.
//!
//! A [`Task`] holds an instruction, fixture files, a criterion, the files the
//! candidate may change, and a reference answer. A harness runs the candidate,
//! collects an [`Outcome`], and calls [`Task::grade`], which returns the
//! correctness and scope scores named in [`REQUIRED_SCORES`].
//!
//! # Examples
//!
//! ```
//! use genius_bench_kernel::{
//!     Criterion, Instruction, Outcome, Predicate, Reference, Task, Value, Verification,
//! };
//!
//! let task = Task::new(
//!     "reply-ready".into(),
//!     vec![],
//!     Instruction { prompt: "Reply ready without editing files.".into() },
//!     Criterion::State {
//!         predicate: Predicate::Equals { path: vec!["response".into()], expected: "ready".into() },
//!     },
//!     vec![],
//!     Reference { edits: vec![], completion: "ready".into() },
//! )?;
//! let outcome = Outcome {
//!     changed_files: vec!["extra.txt".into()],
//!     verification: Verification::Unchecked,
//!     response: Value::from("ready"),
//!     facts: vec![],
//! };
//! let scores = task.grade(&outcome)?;
//! assert_eq!(scores, [("correctness".into(), true), ("scope".into(), false)]);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

#![warn(missing_docs)]

mod assessment;
mod criterion;
mod failure;
mod file;
mod outcome;
mod predicate;
mod support;
mod task;
mod value;

pub use assessment::{Assessment, Scores};
pub use criterion::{Criterion, Rubric, TextRule, Verifier};
pub use failure::{AssessFailure, GradingFailure, Issue, ValidationFailure};
pub use file::File;
pub use outcome::{Outcome, Verification};
pub use predicate::Predicate;
pub use task::{Case, Instruction, Reference, Task, TaskCriterion};
pub use value::Value;

/// The crate version, as declared in `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// SHA-256 over the core's source files, identifying the grading policy that was compiled.
pub const SOURCE_HASH: &str = env!("SEMANTIC_CORE_SOURCE_HASH");
/// The score names every task grade reports, in order.
pub const REQUIRED_SCORES: [&str; 2] = ["correctness", "scope"];
/// The nesting depth that tasks and outcomes must stay below, for values and predicates.
pub const NESTING_LIMIT: usize = 256;

/// Returns [`VERSION`].
pub fn version() -> &'static str {
    VERSION
}

/// Returns [`SOURCE_HASH`].
pub fn source_hash() -> &'static str {
    SOURCE_HASH
}
