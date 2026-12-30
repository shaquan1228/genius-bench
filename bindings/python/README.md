# Python binding

Install from PyPI with pip in your project's environment, then save and run the
[shared grading example](examples/grade_response.py).

```sh
python -m pip install genius-bench-kernel
python grade_response.py
```

The release workflow tests wheels on GIL-enabled CPython 3.12 through 3.14.
They target Linux x86_64 with glibc 2.28 or later and Apple silicon on macOS
11 or later. Installing from the source distribution requires Rust and a C
linker.

Pass a check function to `Task` as `criterion=lambda outcome: outcome.response == "ready"`.
It receives a fresh `CheckOutcome` with plain Python values for the response
and facts. Lists and tuples both arrive as lists, and records arrive as dicts,
so compare with `[...]`, not `(...)`. The check uses Python equality, so `42 == 42.0`
and `True == 1` hold, unlike in a declarative `Equals`. It must return a `bool`.
Tasks with a check compare by task identity.
Use a declarative criterion for a task that you want to export with `to_python()`.
The check supplies correctness for candidate and reference grading. File scope
is scored independently. A verifier harness error takes precedence over the
check, and exceptions raised by the check propagate to the caller.

## Grading a structured answer

For “What is six times seven?”, use this criterion with
`Reference(edits=[], completion={"answer": 42})`. The harness supplies a
dictionary in `Outcome.response`:

```python
from genius_bench import Criterion, Rubric

criterion = Criterion.Answer(rubric=Rubric(expected=[("answer", 42)], text_rule=None))
```

Value arguments accept Python scalars, lists, tuples, and string-keyed
dictionaries. Use `__kernel_value__()` for domain objects, `from_dataclass`
for dataclasses, or `from_pydantic` for Pydantic 2 models. A `Record` preserves
duplicate field names. The [installed-package test](tests/smoke.py) shows an
order adapter, pattern matching, and the distinction between missing and null.

`ValidationError` extends `ValueError` with `case_id` and `issues`.
`GradingError` extends `RuntimeError` and preserves the harness diagnostic.
The wheel includes [type declarations](src/genius_bench/__init__.pyi) and
`py.typed`. `genius_bench.version()` and `genius_bench.source_hash()` identify the installed core.

## Building a wheel

```sh
uv run --project bindings/python maturin build \
    --manifest-path bindings/python/rust/Cargo.toml --release --locked --out dist
```

For the language comparison and the full build and verification commands, see
the [repository README](../../README.md).
