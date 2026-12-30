import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CORE = ROOT / "crates/genius-bench-kernel/src"
SUM_TYPES = {
    "Value": "value.rs",
    "Predicate": "predicate.rs",
    "Verification": "outcome.rs",
    "Assessment": "assessment.rs",
    "Criterion": "criterion.rs",
}


BINDING_NAMES = {
    "File": "SourceFile",
    "ValidationFailure": "ValidationError",
    "GradingFailure": "GradingError",
}
RUST_ONLY = {"AssessFailure"}
GO_TYPES = {
    "Criterion",
    "GradingError",
    "Instruction",
    "Issue",
    "Outcome",
    "Predicate",
    "Reference",
    "SourceFile",
    "Task",
    "ValidationError",
    "Verification",
}


def declared(pattern, *paths):
    return {
        name
        for path in paths
        for name in re.findall(pattern, path.read_text(), re.MULTILINE)
    }


def core_types():
    names = declared(r"^pub (?:struct|enum) (\w+)", *CORE.glob("*.rs"))
    return {BINDING_NAMES.get(name, name) for name in names - RUST_ONLY}


def block(text, opening, indent):
    start = text.index(opening)
    end = text.find(f"\n{indent}end\n" if indent is not None else "\n}\n", start)
    return text[start:end]


def core_variants(name):
    source = re.sub(
        r"^ *///.*\n", "", (CORE / SUM_TYPES[name]).read_text(), flags=re.MULTILINE
    )
    body = block(source, f"pub enum {name} {{", None)
    return {
        variant: re.findall(r"(\w+):", fields or "")
        for variant, fields in re.findall(
            r"^    (\w+)(?: \{([^}]*)\}|\(.*\))?,$", body, re.MULTILINE
        )
    }


def python_variants(name):
    stub = re.sub(
        r'\n[ \t]*"""[\s\S]*?"""(?:\n(?=\n))?',
        "",
        (ROOT / "bindings/python/src/genius_bench/__init__.pyi").read_text(),
    )
    start = stub.index(f"\nclass {name}:\n")
    end = re.compile(r"^\S", re.MULTILINE).search(stub, start + 2).start()
    return {
        variant: re.findall(r'"(\w+)"', fields)
        for variant, fields in re.findall(
            rf"    class (\w+)\({name}\):\n        __match_args__: Final = \(([^)]*)\)",
            stub[start:end],
        )
    }


def ruby_variants(name):
    signature = (ROOT / "bindings/ruby/sig/genius_bench.rbs").read_text()
    body = block(signature, f"  class {name}\n", "  ")
    return {
        variant: re.findall(r"(\w+): ", fields)
        for variant, fields in re.findall(
            rf"    class (\w+) < {name}\n      def self\.new: \(([^)]*)\)", body
        )
    }


class VariantParityTests(unittest.TestCase):
    """Python and Ruby expose one variant shape per core sum type."""

    def test_bindings_declare_every_core_variant_with_the_same_fields(self):
        for name in SUM_TYPES:
            with self.subTest(sum_type=name):
                core = core_variants(name)
                python = python_variants(name)
                ruby = ruby_variants(name)
                self.assertTrue(core)
                self.assertEqual(list(python), list(core))
                self.assertEqual(python, ruby)
                for variant, fields in core.items():
                    if fields:
                        self.assertEqual(python[variant], fields)


class LayoutParityTests(unittest.TestCase):
    """A concept has the same file name in every language."""

    def test_connectors_have_the_core_modules(self):
        core = {path.name for path in CORE.glob("*.rs")}
        for language in ("python", "ruby"):
            with self.subTest(language=language):
                source = ROOT / f"bindings/{language}/rust/src"
                self.assertEqual({path.name for path in source.glob("*.rs")}, core)

    def test_every_type_has_its_own_test_file(self):
        names = {
            re.sub(r"(?<!^)(?=[A-Z])", "_", name).lower()
            for name in core_types() | {"Record"}
        }
        python = {path.name for path in (ROOT / "bindings/python/tests").iterdir()}
        ruby = {path.name for path in (ROOT / "bindings/ruby/spec").iterdir()}
        self.assertEqual({f"test_{name}.py" for name in names} - python, set())
        self.assertEqual({f"{name}_spec.rb" for name in names} - ruby, set())


class TypeParityTests(unittest.TestCase):
    """Bindings offer the core's public types under one set of names."""

    def test_python_and_ruby_offer_every_core_type(self):
        python = declared(
            r"^class (\w+)",
            ROOT / "bindings/python/src/genius_bench/__init__.pyi",
        )
        ruby = declared(r"^  class (\w+)", ROOT / "bindings/ruby/sig/genius_bench.rbs")
        self.assertEqual(core_types() - python, set())
        self.assertEqual(core_types() - ruby, set())

    def test_go_offers_its_documented_subset(self):
        package = ROOT / "bindings/go/genius-bench-kernel"
        go = declared(
            r"^type ([A-Z]\w*)", package / "declarations.go", package / "grade.go"
        )
        self.assertEqual(go & core_types(), GO_TYPES)


if __name__ == "__main__":
    unittest.main()
