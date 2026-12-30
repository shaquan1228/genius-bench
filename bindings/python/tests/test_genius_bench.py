import importlib.metadata
import importlib.util
import os
import shutil
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

import pytest

import genius_bench as k
from factories import kernel


@dataclass
class Answer:
    answer: object


class TestPackage:
    @pytest.mark.parametrize("name", ["py.typed", "__init__.pyi"])
    def test_ships_its_type_declarations(self, name):
        assert (Path(k.__file__).parent / name).is_file()

    def test_loads_a_compiled_module(self):
        origin = importlib.util.find_spec("genius_bench._native").origin
        assert origin.endswith((".so", ".pyd"))

    @pytest.mark.parametrize("name", ["Value", "ValidationError", "GradingError"])
    def test_defines_native_classes_in_the_native_module(self, name):
        assert getattr(k, name).__module__ == "genius_bench._native"

    def test_does_not_import_pydantic(self):
        program = "import sys, genius_bench; sys.exit('pydantic' in sys.modules)"
        assert subprocess.run([sys.executable, "-I", "-c", program]).returncode == 0

    @pytest.mark.skipif(
        "KERNEL_COMPILER_FREE" not in os.environ, reason="compilers are allowed"
    )
    @pytest.mark.parametrize(
        "command", ["cargo", "rustc", "ocamlc", "ocaml", "cc", "clang", "gcc"]
    )
    def test_runs_without_a_compiler(self, command):
        assert shutil.which(command) is None


class TestVersion:
    def test_matches_the_installed_distribution(self):
        assert k.version() == importlib.metadata.version("genius-bench-kernel")


class TestSourceHash:
    def test_is_a_sha_256(self):
        assert len(bytes.fromhex(k.source_hash())) == 32

    @pytest.mark.skipif(
        "KERNEL_SOURCE_HASH" not in os.environ, reason="no declared identity"
    )
    def test_matches_the_declared_identity(self):
        assert k.source_hash() == os.environ["KERNEL_SOURCE_HASH"]


class TestConstants:
    def test_names_the_required_scores(self):
        assert k.REQUIRED_SCORES == ("correctness", "scope")

    def test_sets_the_nesting_limit(self):
        assert k.NESTING_LIMIT == 256


class TestFromDataclass:
    def test_projects_fields(self):
        assert k.from_dataclass(value=Answer(answer=42)) == kernel({"answer": 42})

    def test_projects_nested_dataclasses(self):
        nested = Answer(answer=[Answer(answer=42)])
        assert k.from_dataclass(value=nested) == kernel({"answer": [{"answer": 42}]})

    @pytest.mark.parametrize("value", [{"answer": 42}, Answer])
    def test_rejects_anything_but_an_instance(self, value):
        with pytest.raises(TypeError):
            k.from_dataclass(value=value)

    def test_rejects_a_cycle(self):
        recursive = Answer(answer=[])
        recursive.answer.append(recursive)
        with pytest.raises(ValueError, match="[Cc]ycl"):
            k.from_dataclass(value=recursive)


class TestFromPydantic:
    def test_projects_fields(self):
        pydantic = pytest.importorskip("pydantic")

        class AnswerModel(pydantic.BaseModel):
            answer: int

        assert k.from_pydantic(value=AnswerModel(answer=42)) == kernel({"answer": 42})

    def test_rejects_anything_but_a_model(self):
        pytest.importorskip("pydantic")
        with pytest.raises(TypeError):
            k.from_pydantic(value=Answer(answer=42))
