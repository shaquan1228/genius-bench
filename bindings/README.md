# Language bindings

The grading rules live once, in the Rust core at
[`crates/genius-bench-kernel`](../crates/genius-bench-kernel). Each binding
makes that core callable from one language, and every binding has two halves:

- `rust/` is the connector, a Rust crate named `genius-bench-<language>`. It
  converts values and calls between the language and the core.
- The package folder is the code that users import. Its name and place follow
  the language's own conventions.

| Language | Connector | Package | Public API declarations |
| --- | --- | --- | --- |
| [Python](python/README.md) | [`python/rust/`](python/rust) | [`python/src/genius_bench/`](python/src/genius_bench) | [`__init__.pyi`](python/src/genius_bench/__init__.pyi) |
| [Ruby](ruby/README.md) | [`ruby/rust/`](ruby/rust) | [`ruby/lib/`](ruby/lib) | [`genius_bench.rbs`](ruby/sig/genius_bench.rbs) |
| [Go](go/README.md) | [`go/rust/`](go/rust) | [`go/genius-bench-kernel/`](go/genius-bench-kernel) | [`declarations.go`](go/genius-bench-kernel/declarations.go), [`grade.go`](go/genius-bench-kernel/grade.go) |

## Where to make a change

- **Validation, predicates, grading, or score names:** change the core. The
  bindings must not reimplement these rules. Add a case to
  [`conformance/`](../conformance), which every language runs.
- **How a value or call crosses into a language:** change that binding's `rust/`.
- **What users see in a language:** change the package folder and its public API
  declarations, and usually `rust/` as well.

For Go, the memory layout in [`grade.h`](go/genius-bench-kernel/grade.h) must
match [`go/rust/src/lib.rs`](go/rust/src/lib.rs).

## Check one binding

Complete the [development setup](../README.md#development) first, then run one of
these from the repository root:

```sh
python3 bindings/python/check.py
python3 bindings/ruby/check.py
python3 bindings/go/check.py
```

`make check` runs all three and the core tests.

## Language-specific details

- **Python:** maturin builds `python/rust/` into the package as `genius_bench._native`.
- **Ruby:** native extensions usually live in `ext/`. This gem keeps its
  extension, including `extconf.rb`, in `ruby/rust/` to match the other bindings.
- **Go:** the folder path is the public install path, so renaming
  `go/genius-bench-kernel/` breaks users' imports. Releases bundle the compiled
  connector, so Go users do not need Rust.
