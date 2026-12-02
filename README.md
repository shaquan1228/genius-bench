# Genius Bench

Genius Bench grades an observed outcome against a task declaration. The Rust
core checks file scope and records the result of a local callback or a declarative criterion. Python, Ruby, and Go call
that core through native bindings.

## Install

After the first registry release, add Genius Bench to an existing project with
your language's package manager. To try it from this checkout, run the
[development checks](#development).

| Language | Command | Import |
| --- | --- | --- |
| Rust | `cargo add genius-bench-kernel` | `genius_bench_kernel` |
| Python | `python -m pip install genius-bench-kernel` | `kernel` |
| Ruby | `bundle add genius-bench-kernel` | `require "genius_bench"` |
| Go | `go get github.com/shaquan1228/genius-bench/bindings/go/genius-bench-kernel` | `bench "github.com/shaquan1228/genius-bench/bindings/go/genius-bench-kernel"` |

The Rust crate requires Rust 1.85 or later. The [Python](bindings/python/README.md)
and [Ruby](bindings/ruby/README.md) guides list the interpreter and system
versions supported by the prebuilt packages.
Go requires cgo and a C toolchain to link the bundled Rust archive.

## Supported Languages

The examples ask the candidate to reply with `ready` and leave the files alone.
Each task takes a criterion. In these examples the criterion is a function that reads the outcome and returns a boolean.
The candidate replies with `ready` and edits `extra.txt`. The grader reports
`correctness true` and `scope false`.

| Language and example | Correctness check |
| --- | --- |
| [Go](bindings/go/genius-bench-kernel/examples/grade_response/main.go) | `Criterion: func(outcome bench.Outcome) bool { return outcome.Response == "ready" }` |
| [Python](bindings/python/examples/grade_response.py) | `criterion=lambda outcome: outcome.response == "ready"` |
| [Ruby](bindings/ruby/examples/grade_response.rb) | `criterion: ->(outcome) { outcome.response == "ready" }` |
| [Rust](crates/semantic-core/examples/grade_response.rs) | `\|outcome: &Outcome\| outcome.response == "ready"` |

Callbacks run in the language that defines them. For a portable declaration,
Rust, Python, and Ruby support state predicates, answer rubrics, and code
verifiers. Go supports state tasks with presence and equality predicates.

## What the core grades

A task holds an instruction, fixture files, a criterion, allowed files, and a
reference. Rust validates the declaration at construction. A harness collects
an outcome containing the candidate's response, changed files, verification
status, and observed facts. The core grades in memory. A verifier harness failure
returns a structured error so the caller can distinguish it from a failed score.

A public case contains the identity, prompt, and public files, including any
explicitly public tools. The task retains the reference answer, private checks,
and verifier input. The [Genius eval library](https://github.com/shaquan1228/genius)
owns execution, verification environments, and evidence collection.

## Development

Install Rust from `rust-toolchain.toml`, Ruby from `.tool-versions`, Go 1.22 or
newer, a C compiler, uv, and CPython 3.12. From the repository root, run:

```sh
cargo fetch --locked
cargo fetch --locked --manifest-path bindings/go/native/Cargo.toml
cargo fetch --locked --manifest-path bindings/ruby/Cargo.toml
uv sync --project bindings/python --locked --no-install-project --python 3.12
bundle install --gemfile bindings/ruby/Gemfile
make check
make install-hooks
```

`make check` runs the four linked examples and checks their output. It also
tests the Rust core and Go binding, installs a Python wheel built from the
source distribution, and verifies both the Ruby source gem and host platform
gem. `make clean` removes build output.

See the [contributor rules](CONTRIBUTING.md) and [release notes](CHANGELOG.md).
