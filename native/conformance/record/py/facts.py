"""Records CPython's facts for each Python source of a case set (plan 0686, task 12; "The proof":
the oracle of the facts is `ast` and `tokenize`). Each source is read by each interpreter in a
process of its own.

    python3 facts.py <case set> <python> [<python> ...]

`<case set>` holds `inputs/*.py`, each a valid module; the facts are written to its `cases.json`,
keyed by each interpreter's `major.minor`, in the shape `eess_py_native::facts::to_json` gives:
imports, definitions, calls, changes of `__all__` and the comments a rule reads. Text facts are
`ast.get_source_segment`; a line is `lineno`, a column `col_offset` (bytes of UTF-8 into the line).
The facts are CPython's: never edited, never written from native.
"""

import hashlib
import json
import pathlib
import subprocess
import sys

# Runs in the interpreter being recorded: the facts of one file, as one line of JSON.
ORACLE = r"""
import ast, io, json, sys, tokenize

path = sys.argv[1]
with open(path, "rb") as f:
    data = f.read()
source = data.decode("utf-8")
tree = ast.parse(data, path)


def segment(node):
    return ast.get_source_segment(source, node)


def is_name(expr, name):
    return isinstance(expr, ast.Name) and expr.id == name


def string_list(expr):
    if not isinstance(expr, (ast.List, ast.Tuple)):
        return None
    names = []
    for elt in expr.elts:
        if not (isinstance(elt, ast.Constant) and isinstance(elt.value, str)):
            return None
        names.append(elt.value)
    return names


def is_type_checking(test):
    return (isinstance(test, ast.Name) and test.id == "TYPE_CHECKING") or (
        isinstance(test, ast.Attribute) and test.attr == "TYPE_CHECKING"
    )


def names_import_error(expr):
    if isinstance(expr, ast.Name):
        return expr.id in ("ImportError", "ModuleNotFoundError")
    if isinstance(expr, ast.Attribute):
        return expr.attr in ("ImportError", "ModuleNotFoundError")
    if isinstance(expr, ast.Tuple):
        return any(names_import_error(elt) for elt in expr.elts)
    return False


def is_type_ignore(comment):
    rest = comment[1:].lstrip()
    if not rest.startswith("type:"):
        return False
    rest = rest[len("type:"):].lstrip()
    if not rest.startswith("ignore"):
        return False
    rest = rest[len("ignore"):]
    return rest == "" or rest[0] == "[" or rest[0] == "#" or rest[0].isspace()


def all_change(stmt):
    if isinstance(stmt, ast.Assign) and len(stmt.targets) == 1 and is_name(stmt.targets[0], "__all__"):
        return "=", string_list(stmt.value)
    if isinstance(stmt, ast.AnnAssign) and is_name(stmt.target, "__all__") and stmt.value is not None:
        return "=", string_list(stmt.value)
    if isinstance(stmt, ast.AugAssign) and isinstance(stmt.op, ast.Add) and is_name(stmt.target, "__all__"):
        return "+=", string_list(stmt.value)
    if isinstance(stmt, ast.Expr) and isinstance(stmt.value, ast.Call):
        call = stmt.value
        method = call.func
        if (
            isinstance(method, ast.Attribute)
            and is_name(method.value, "__all__")
            and len(call.args) == 1
            and not call.keywords
        ):
            arg = call.args[0]
            if method.attr == "extend":
                return "extend", string_list(arg)
            if method.attr == "append":
                if isinstance(arg, ast.Constant) and isinstance(arg.value, str):
                    return "append", [arg.value]
                return "append", None
    return None


class Facts:
    def __init__(self):
        self.imports, self.defs, self.calls, self.all = [], [], [], []
        self.type_checking = self.import_error = self.function = 0
        self.scope = []

    def context(self):
        return {
            "type_checking": self.type_checking > 0,
            "try_import_error": self.import_error > 0,
            "function": self.function > 0,
        }

    def qualname(self, name):
        return ".".join(self.scope + [name])

    def body(self, stmts, in_class=False):
        for stmt in stmts:
            self.stmt(stmt, in_class)

    def stmt(self, stmt, in_class):
        if self.function == 0 and not in_class and not self.scope:
            change = all_change(stmt)
            if change is not None:
                self.all.append({"line": stmt.lineno, "op": change[0], "names": change[1]})
        if isinstance(stmt, ast.Import):
            for alias in stmt.names:
                self.imports.append({
                    "line": stmt.lineno, "kind": "import", "module": alias.name, "level": 0,
                    "name": None, "asname": alias.asname, **self.context(),
                })
        elif isinstance(stmt, ast.ImportFrom):
            for alias in stmt.names:
                self.imports.append({
                    "line": stmt.lineno, "kind": "from", "module": stmt.module, "level": stmt.level,
                    "name": alias.name, "asname": alias.asname, **self.context(),
                })
        elif isinstance(stmt, (ast.FunctionDef, ast.AsyncFunctionDef)):
            self.function_def(stmt, in_class)
        elif isinstance(stmt, ast.ClassDef):
            self.class_def(stmt, in_class)
        elif isinstance(stmt, ast.If) and is_type_checking(stmt.test):
            self.node(stmt.test)
            self.type_checking += 1
            self.body(stmt.body)
            self.type_checking -= 1
            self.body(stmt.orelse)
        elif isinstance(stmt, (ast.Try, getattr(ast, "TryStar", ast.Try))) and any(
            handler.type is not None and names_import_error(handler.type) for handler in stmt.handlers
        ):
            self.import_error += 1
            self.body(stmt.body)
            for handler in stmt.handlers:
                self.node(handler)
            self.import_error -= 1
            self.body(stmt.orelse)
            self.body(stmt.finalbody)
        else:
            self.children(stmt)

    def params(self, args):
        positional = args.posonlyargs + args.args
        first_default = len(positional) - len(args.defaults)
        params = []
        for at, arg in enumerate(positional):
            kind = "posonly" if at < len(args.posonlyargs) else "arg"
            params.append(self.param(arg, kind, at >= first_default))
        if args.vararg is not None:
            params.append(self.param(args.vararg, "vararg", False))
        for arg, default in zip(args.kwonlyargs, args.kw_defaults):
            params.append(self.param(arg, "kwonly", default is not None))
        if args.kwarg is not None:
            params.append(self.param(args.kwarg, "kwarg", False))
        return params

    def param(self, arg, kind, default):
        annotation = segment(arg.annotation) if arg.annotation is not None else None
        return {"name": arg.arg, "kind": kind, "annotation": annotation, "default": default}

    def function_def(self, stmt, in_class):
        self.defs.append({
            "line": stmt.lineno, "name": stmt.name, "qualname": self.qualname(stmt.name),
            "in_class": in_class, "decorators": [segment(d) for d in stmt.decorator_list],
            "kind": "function", "async": isinstance(stmt, ast.AsyncFunctionDef),
            "params": self.params(stmt.args),
            "returns": segment(stmt.returns) if stmt.returns is not None else None,
        })
        for decorator in stmt.decorator_list:
            self.node(decorator)
        for type_param in getattr(stmt, "type_params", []):
            self.node(type_param)
        self.node(stmt.args)
        if stmt.returns is not None:
            self.node(stmt.returns)
        self.scope += [stmt.name, "<locals>"]
        self.function += 1
        self.body(stmt.body)
        self.function -= 1
        del self.scope[-2:]

    def class_def(self, stmt, in_class):
        items = [((b.lineno, b.col_offset), segment(b)) for b in stmt.bases]
        for keyword in stmt.keywords:
            value = segment(keyword.value)
            text = f"{keyword.arg}={value}" if keyword.arg is not None else f"**{value}"
            items.append(((keyword.lineno, keyword.col_offset), text))
        items.sort(key=lambda item: item[0])
        self.defs.append({
            "line": stmt.lineno, "name": stmt.name, "qualname": self.qualname(stmt.name),
            "in_class": in_class, "decorators": [segment(d) for d in stmt.decorator_list],
            "kind": "class", "bases": [text for _, text in items],
        })
        for decorator in stmt.decorator_list:
            self.node(decorator)
        for type_param in getattr(stmt, "type_params", []):
            self.node(type_param)
        for base in stmt.bases:
            self.node(base)
        for keyword in stmt.keywords:
            self.node(keyword)
        self.scope.append(stmt.name)
        self.body(stmt.body, in_class=True)
        self.scope.pop()

    def node(self, node):
        if isinstance(node, ast.stmt):
            self.stmt(node, False)
            return
        if isinstance(node, ast.Call):
            self.calls.append({"line": node.lineno, "col": node.col_offset, "callee": segment(node.func)})
        self.children(node)

    def children(self, node):
        for child in ast.iter_child_nodes(node):
            self.node(child)


facts = Facts()
facts.body(tree.body)
# Calls in source order; where two start at one place (`f()()`), the one around the other first.
facts.calls.sort(key=lambda call: (call["line"], call["col"], -len(call["callee"])))
comments = []
for token in tokenize.generate_tokens(io.StringIO(source).readline):
    if token.type != tokenize.COMMENT:
        continue
    if is_type_ignore(token.string):
        kind = "type_ignore"
    elif "eess-exclude" in token.string:
        kind = "eess_exclude"
    else:
        continue
    comments.append({"line": token.start[0], "kind": kind, "text": token.string})
print(json.dumps({
    "imports": facts.imports, "defs": facts.defs, "calls": facts.calls, "all": facts.all,
    "comments": comments,
}))
"""


def version(python: str) -> tuple[str, str]:
    """The interpreter's `major.minor` and its full version."""
    out = subprocess.run(
        [python, "-I", "-c", "import platform; print(platform.python_version())"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    return ".".join(out.split(".")[:2]), out


def answer(python: str, path: pathlib.Path) -> dict:
    out = subprocess.run(
        [python, "-I", "-c", ORACLE, str(path)], check=True, capture_output=True, text=True
    ).stdout
    return json.loads(out)


def main() -> None:
    folder = pathlib.Path(sys.argv[1])
    pythons = sys.argv[2:]
    if not pythons:
        sys.exit("usage: facts.py <case set> <python> [<python> ...]")
    versions = {python: version(python) for python in pythons}
    cases = []
    for path in sorted((folder / "inputs").glob("*.py")):
        data = path.read_bytes()
        cases.append(
            {
                "file": path.name,
                "bytes": len(data),
                "sha256": hashlib.sha256(data).hexdigest(),
                "answers": {minor: answer(python, path) for python, (minor, _) in versions.items()},
            }
        )
    doc = {
        "schema": "eess-py-facts/1",
        "oracle": "ast.parse and tokenize.generate_tokens of the source, each file in its own process",
        "recorder": "native/conformance/record/py/facts.py",
        "pythons": {minor: full for minor, full in versions.values()},
        "cases": cases,
    }
    (folder / "cases.json").write_text(json.dumps(doc, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
