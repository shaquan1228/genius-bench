# Genius Bench

Genius Bench grades an observed outcome against a task declaration. The Rust
core evaluates the task's criterion and file scope. Python, Ruby, and Go call
that core through native bindings.

## Install

After the first registry release, add Genius Bench to an existing project with
your language's package manager. To try it from this checkout, run the
[development checks](#development).

| Language | Command | Import |
| --- | --- | --- |
| Rust | `cargo add genius-bench-kernel` | `genius_bench_kernel` |
| Python | `python -m pip install genius-bench-kernel` | `genius_bench` |
| Ruby | `bundle add genius-bench-kernel` | `require "genius_bench"` |
| Go | `go get github.com/shaquan1228/genius-bench/bindings/go/genius-bench-kernel` | `bench "github.com/shaquan1228/genius-bench/bindings/go/genius-bench-kernel"` |

The Rust crate requires Rust 1.85 or later. The [Python](bindings/python/README.md)
and [Ruby](bindings/ruby/README.md) guides list the interpreter and system
versions supported by the prebuilt packages.
Go requires cgo and a C toolchain to link the bundled Rust archive.

## Supported Languages

The task asks the candidate to reply with `ready` without editing files. Its
criterion is a check: a function in your language that reads the outcome and
returns a boolean. The candidate replies with `ready` and edits `extra.txt`.
Every example prints the same two scores, in order:

```text
correctness true
scope false
```

| Language and example | Check | Grade the outcome |
| --- | --- | --- |
| [Go](bindings/go/genius-bench-kernel/examples/grade_response/main.go) | `bench.Check(func(outcome bench.Outcome) bool { return outcome.Response() == "ready" })` | `task.Grade(outcome)` |
| [Python](bindings/python/examples/grade_response.py) | `lambda outcome: outcome.response == "ready"` | `task.grade(outcome=outcome)` |
| [Ruby](bindings/ruby/examples/grade_response.rb) | `->(outcome) { outcome.response == "ready" }` | `task.grade(outcome: outcome)` |
| [Rust](crates/genius-bench-kernel/examples/grade_response.rs) | `\|outcome: &Outcome\| outcome.response == "ready"` | `task.grade(&outcome)` |

A check runs in the language that defines it and uses that language's equality.
The core still scores file scope and rejects a verifier harness failure before
the check runs. A task with a check cannot be exported or compared by value.

For a portable task, declare the criterion instead. The core evaluates it the
same way in every language:

```python
criterion = Criterion.State(
    predicate=Predicate.Equals(path=["response"], expected="ready")
)
```

Rust, Python, and Ruby support state predicates, answer rubrics, and code
verifiers. Go supports state tasks with `Present` and `Equals` predicates.

## What the core grades

A task holds an instruction, fixture files, a criterion, allowed files, and a
reference. Rust validates the declaration at construction. A harness collects
an outcome containing the candidate's response, changed files, verification
status, and observed facts. The core grades in memory. A verifier harness failure
returns a structured error so the caller can distinguish it from a failed score.

Every grade is two pass or fail scores, `correctness` and `scope`. The core
gives no partial credit and runs no model-graded judgments: a criterion is
deterministic, so the same outcome always earns the same scores. Lists,
records, and predicates nest fewer than 256 levels.

A public case contains the identity, prompt, and public files, including any
explicitly public tools. The task retains the reference answer, private checks,
and verifier input. The [Genius eval library](https://github.com/shaquan1228/genius)
owns execution, verification environments, and evidence collection.

## Development

Install Rust from `rust-toolchain.toml`, Ruby from `.tool-versions`, Go 1.22 or
newer, a C compiler, uv, and CPython 3.12. From the repository root, run:

```sh
cargo fetch --locked
cargo fetch --locked --manifest-path conformance/Cargo.toml
cargo fetch --locked --manifest-path bindings/go/rust/Cargo.toml
cargo fetch --locked --manifest-path bindings/ruby/Cargo.toml
uv sync --project bindings/python --locked --no-install-project --python 3.12
bundle install --gemfile bindings/ruby/Gemfile
make check
make install-hooks
```

`make check` lints the repository, runs the shared [conformance cases](conformance)
in every language, and runs the four linked examples and checks their output. It also
tests the Rust core and Go binding, installs a Python wheel built from the
source distribution, and verifies both the Ruby source gem and host platform
gem. `make clean` removes build output.

The Rust API is documented in the crate (`cargo doc --open`). Python editors
show the docstrings in the package's [type declarations](bindings/python/src/genius_bench/__init__.pyi).

The [bindings guide](bindings/README.md) maps each language's code.
See the [contributor rules](CONTRIBUTING.md) and [release notes](CHANGELOG.md).
