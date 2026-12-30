import os
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

import tree_sitter_bash
from coverage import Coverage
from radon.complexity import add_inner_blocks, cc_visit
from radon.visitors import Function
from tree_sitter import Language, Parser

ROOT = Path(__file__).resolve().parents[1]
MAX_CRAP = 5
PYTHON_SOURCES = (
    "scripts/release_version.py",
    "scripts/stage_release.py",
    "bindings/go/verify_module.py",
)
SHELL_DECISIONS = {
    "if_statement",
    "elif_clause",
    "for_statement",
    "c_style_for_statement",
    "while_statement",
    "case_item",
    "&&",
    "||",
}
SHELL_COMMANDS = {
    "command",
    "declaration_command",
    "test_command",
    "variable_assignment",
}

TRACE_SETUP = """exec 9>>"$GENIUS_BASH_COVERAGE"
genius_script_directory=$PWD
set -o functrace
trap 'printf "%s\\t%s\\t%s\\n" "$genius_script_directory" "${BASH_SOURCE[0]:-}" "$LINENO" >&9' DEBUG
"""


def run_tests(directory):
    config = directory / "coverage.ini"
    config.write_text("[run]\npatch = subprocess\n")
    coverage = Coverage(config_file=config, data_file=directory / "python")
    shell_setup = directory / "bash-env"
    shell_setup.write_text(TRACE_SETUP)
    shell_trace = directory / "bash-trace"
    subprocess.run(
        [
            sys.executable,
            "-m",
            "coverage",
            "run",
            "--rcfile",
            str(config),
            "-m",
            "unittest",
            "discover",
            "-s",
            "scripts/tests",
        ],
        cwd=ROOT,
        env={
            **os.environ,
            "COVERAGE_FILE": str(coverage.config.data_file),
            "BASH_ENV": str(shell_setup),
            "GENIUS_BASH_COVERAGE": str(shell_trace),
        },
        check=True,
    )
    coverage.combine(strict=True)
    return coverage, read_shell_trace(shell_trace)


def read_shell_trace(trace):
    covered = {}
    for record in trace.read_text().splitlines():
        directory, source, line = record.split("\t")
        path = (Path(directory) / source).resolve()
        covered.setdefault(path, set()).add(int(line))
    return covered


def crap(complexity, executable, covered):
    missed_fraction = 1 - len(executable & covered) / len(executable)
    return complexity + complexity**2 * missed_fraction**3


def python_scores(coverage):
    for source in PYTHON_SOURCES:
        path = ROOT / source
        _, statements, excluded, missing, _ = coverage.analysis2(str(path))
        covered = set(statements) - set(missing)
        executable = set(statements) | set(excluded)
        for function in add_inner_blocks(cc_visit(path.read_text())):
            if not isinstance(function, Function):
                continue
            lines = executable.intersection(
                range(function.lineno + 1, function.endline + 1)
            )
            if not lines:
                raise ValueError(f"No executable lines for {source}:{function.lineno}")
            yield (
                crap(function.complexity, lines, covered),
                source,
                function.lineno,
                function.name,
            )


def walk(node):
    yield node
    for child in node.children:
        yield from walk(child)


def shell_function(function):
    body = function.child_by_field_name("body")
    nodes = tuple(walk(body))
    decisions = [
        node
        for node in nodes
        if node.type in SHELL_DECISIONS
        and not (node.type == "case_item" and node.named_children[0].text == b"*")
    ]
    commands = {
        (node.start_point.row + 1, node.end_point.row + 1)
        for node in nodes
        if node.type in SHELL_COMMANDS and node.parent.type != "declaration_command"
    }
    return 1 + len(decisions), commands


def shell_scores(coverage):
    parser = Parser(Language(tree_sitter_bash.language()))
    for path in sorted((ROOT / "scripts").glob("*.sh")):
        tree = parser.parse(path.read_bytes())
        if tree.root_node.has_error:
            raise ValueError(f"Cannot parse {path.relative_to(ROOT)}")
        for function in walk(tree.root_node):
            if function.type != "function_definition":
                continue
            complexity, commands = shell_function(function)
            observed = coverage.get(path, set())
            covered = {
                line_range
                for line_range in commands
                if observed.intersection(line_range)
            }
            score = crap(complexity, commands, covered)
            name = function.child_by_field_name("name").text.decode()
            yield score, str(path.relative_to(ROOT)), function.start_point.row + 1, name


def main():
    with TemporaryDirectory(prefix="release-crap-") as directory:
        python_coverage, shell_coverage = run_tests(Path(directory))
        scores = sorted(
            [*python_scores(python_coverage), *shell_scores(shell_coverage)],
            reverse=True,
        )
    maximum = scores[0][0]
    for score, path, line, name in scores:
        print(f"{score:.3f}  {path}:{line}  {name}")
    print(f"Maximum release CRAP score {maximum:.3f} (limit {MAX_CRAP})")
    return int(maximum > MAX_CRAP)


if __name__ == "__main__":
    sys.exit(main())
