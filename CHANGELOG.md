# Changelog

## Unreleased

- Python: `Task` can no longer be subclassed. Its type declaration already marked
  it as final. Its methods, arguments, and results are unchanged.
- Python: the package now imports as `genius_bench` instead of `kernel`.
  Replace `import kernel` with `import genius_bench`. The distribution name
  `genius-bench-kernel` is unchanged.
- Rust: the core enforces `NESTING_LIMIT` itself. `Task::new` reports a predicate,
  rubric value, or reference completion nested too deeply as a validation issue,
  and grading an outcome nested too deeply returns a verification harness error.
  The bindings already rejected these values when converting them, except a
  deep reference completion, which Python now rejects when the `Task` is built
  instead of when its reference is graded.
- Python and Ruby: building a `Task` with a predicate nested too deeply raises
  `ValidationError`, like every other invalid declaration. It still inherits
  from `ValueError` in Python and `ArgumentError` in Ruby.
- Rust and Python: every public item is documented. The `missing_docs` lint
  and a stub test keep it that way. CONTRIBUTING now asks for API docstrings in
  each language's standard convention instead of forbidding them.

## 0.1.0

- Go, Python, Ruby, and Rust tasks accept a check: a function in the host
  language that decides correctness from the outcome. The core still scores file
  scope, orders scores, and reports verifier harness failures first.
- Rust crate `genius-bench-kernel`: values, predicates, validated tasks, public case projections,
  grading, structured failures, and compiled source identity.
- Python package `genius-bench-kernel`: typed native bindings, wheels for
  Linux x86_64 and macOS arm64, tested with GIL-enabled CPython 3.12–3.14.
- Ruby gem `genius-bench-kernel`: native bindings, source and platform gems
  for Ruby 3.2 through 3.4 on Linux x86_64 and macOS arm64.
- Go module `genius-bench-kernel` with bundled Rust archives for Linux amd64
  and macOS arm64: construct validated state tasks with presence and equality predicates over string, boolean, or null values,
  grade outcomes and references, and inspect ordered scores and typed errors.
