import ast
from pathlib import Path

import genius_bench


def _undocumented(nodes, prefix=""):
    for node in nodes:
        if isinstance(node, ast.ClassDef):
            name = prefix + node.name
            if ast.get_docstring(node) is None:
                yield name
            yield from _undocumented(node.body, f"{name}.")
        elif isinstance(node, ast.FunctionDef):
            dunder = node.name.startswith("__") and node.name.endswith("__")
            decorators = {getattr(item, "id", None) for item in node.decorator_list}
            if (
                not dunder
                and "property" not in decorators
                and ast.get_docstring(node) is None
            ):
                yield prefix + node.name


def test_installed_stub_documents_every_class_and_method():
    stub = Path(genius_bench.__file__).with_name("__init__.pyi")
    assert list(_undocumented(ast.parse(stub.read_text()).body)) == []
