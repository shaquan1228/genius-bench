# Changelog

## 0.1.0

The [Python grading example](bindings/python/examples/grade_response.py)
uses a callback to check the response with ordinary equality. The candidate answers and edits
`extra.txt`, so the grader reports `correctness true` and `scope false`.

- Go, Python, Ruby, and Rust tasks can grade correctness with a local function over the outcome. File scope and score order are shared across languages.
- Rust crate `genius-bench-kernel`: values, predicates, validated tasks, public case projections,
  grading, structured failures, and compiled source identity.
- Python package `genius-bench-kernel`: typed native bindings, wheels for
  Linux x86_64 and macOS arm64, tested with GIL-enabled CPython 3.12–3.14.
- Ruby gem `genius-bench-kernel`: native bindings, source and platform gems
  for Ruby 3.2 through 3.4 on Linux x86_64 and macOS arm64.
- Go module `genius-bench-kernel` with bundled Rust archives for Linux amd64
  and macOS arm64: construct validated state tasks with presence and equality predicates over string, boolean, or null values,
  grade outcomes and references, and inspect ordered scores and typed errors.
