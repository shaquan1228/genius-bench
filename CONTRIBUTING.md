# Contributing

1. **Write technical English.** Code, APIs, and documentation should
   read as precise technical English. Use established evaluation terms, explicit
   names, and named arguments where supported. Prefer `task.assess(outcome=...)`
   to a generic `process(data)`.

2. **Give semantics one owner.** The core owns validation, predicate meaning,
   grading, and required score names. Bindings convert values and calls;
   integrations adapt SDKs. Keep domain policy out of those adapters.

3. **Keep the core pure and reusable.** Genius retains HF Jobs, Docker, Inspect,
   execution, filesystem access, networking, and provider configuration. This
   repository owns semantic grading and language bindings. Consumer domain
   types project to core values through explicit adapters.

4. **Establish invariants at construction.** Use validated constructors,
   explicit alternatives, immutable values, and copied collection snapshots.
   Return structured validation issues. Conversions must preserve the declared
   value types and semantics.

5. **Separate public inputs from private grading material.** Derive candidate
   cases from validated tasks. Keep reference answers, private checks, and
   verifier input out of candidate projections. Consumers execute verification
   in a fresh grader environment.

6. **Preserve failure meaning and evidence.** An incorrect or malformed candidate
   answer differs from a harness failure. Keep verification statuses distinct,
   retain diagnostics, and record which installed grading policy produced a
   result.

7. **Verify public APIs.** Test semantic operations, validation, conversion,
   projections, and failure paths through the core and each binding. Use Genius
   as the first integration proof. Test packaged installations outside the
   source checkout.

8. **Keep changes focused and verifiable.** State the behavior changed and the
   checks run. Add tests for meaningful behavior and failure paths. Document
   supported runtime/platform combinations before promising compiler-free
   installation on them.

9. **Humans own the code.** Do not add LLM attribution tags, coauthor trailers,
   model badges, generated-by-LLM notices, or agent signatures to source,
   documentation, commits, or PRs.

10. **Document the public API, and nothing else.** Give every public item a
    docstring in its language's standard convention. Rust follows the
    [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/documentation.html):
    a one-line summary, then `# Errors` and `# Examples` sections where they
    apply. Python follows [PEP 257](https://peps.python.org/pep-0257/) with
    [Google style](https://google.github.io/styleguide/pyguide.html#38-comments-and-docstrings)
    sections, written in the `.pyi` stubs that editors read. The `missing_docs`
    lint and Ruff's `D` rules enforce both. The Go and Ruby bindings adopt GoDoc
    and YARD the next time their public API changes. Keep the existing comments
    that cite sources for semantic definitions. Add no other comments: put other
    explanations in documentation, commits, or PRs. Interpreter directives and
    language attributes remain valid.

11. **Write Ruby specs the Better Specs way.** Follow
    [betterspecs.org](https://www.betterspecs.org/): describe `.class_methods`
    and `#instance_methods`, start contexts with "when", "with", or "without",
    keep descriptions short and in the present tense without "should", use
    `expect` syntax with `subject` and `let`, keep isolated examples to one
    expectation, cover valid, edge, and invalid inputs, prefer readable
    matchers, and mock sparingly. Python tests follow the same structure: a class
    for each method or context, and one behavior in each test.

12. **Name things by each language's official convention.** Linters enforce the
    identifiers.

    | Language | Convention | Enforced by |
    | --- | --- | --- |
    | Rust | [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/naming.html) | rustc and clippy |
    | Python | [PEP 8](https://peps.python.org/pep-0008/#naming-conventions) | Ruff's `N` rules |
    | Ruby | [Ruby Style Guide](https://rubystyle.guide/#naming-conventions) | RuboCop's `Naming` rules |
    | Go | [Effective Go](https://go.dev/doc/effective_go#names) | review |

    Name source files in `snake_case`, and packages, crates, and workflows in
    `kebab-case`. Import names follow the language. Use the core's name for a
    concept in every binding, with three exceptions: `File`, `ValidationFailure`,
    and `GradingFailure` are `SourceFile`, `ValidationError`, and `GradingError`.

13. **Add a conformance case when grading or validation changes.** The files in
    `conformance/` state the expected result once, and every language runs them.
    The Rust runner is a separate crate there, so the core has no JSON dependency.
    Put a case in `basic.json` when all four languages support it, and in
    `full.json` when Go does not.

## Release preparation

Update the version in `Cargo.toml`, `bindings/python/pyproject.toml`, and
`bindings/ruby/lib/genius_bench/version.rb` together with the lockfiles and
changelog. Run `make check` and confirm the package workflows pass on the
candidate commit. The current Go module path supports stable v0 and v1
releases. Version 2 requires a major-version suffix in the module path and imports.

Run `make check-release-crap` to check the release shell scripts, registry
staging, version validation, and Go module verification. CI uses per-function
cyclomatic complexity and line coverage from the release tests. Any score
above 5 fails the check.
