"""Records CPython's facts for each Python source of a case set (plan 0686, tasks 11 to 16; "The
proof": the oracle of the facts is CPython's `ast`, `symtable`, `compile` and `tokenize`). Each
source is read by each interpreter in a process of its own.

    python3 facts.py <case set> <python> [<python> ...]

`<case set>` holds `inputs/*.py`; the facts are written to its `cases.json`, keyed by each
interpreter's `major.minor`, in the shape `eess_py_native::facts::Facts` serialises to, or, where a
version cannot parse a source (a `lazy` import before 3.15), that version's syntax error. The lists,
and which of their fields are CPython's answer and which eess-py's classification written here as
eess-py-native writes it, are in `native/conformance/SCHEMA.md` (`eess-py-facts/1`). The facts are
never edited, never written from native.
"""

import hashlib
import json
import pathlib
import subprocess
import sys

# Runs in the interpreter being recorded: the facts of one file, as one line of JSON.
ORACLE = r"""
import ast, io, json, symtable, sys, tokenize

path = sys.argv[1]
with open(path, "rb") as f:
    data = f.read()
# A byte-order mark is not part of the source CPython reads (`col_offset` counts after it).
source = data.decode("utf-8-sig")
try:
    tree = ast.parse(data, path)
except SyntaxError as e:
    # Syntax this version does not have (`lazy import` before 3.15): no facts, its answer.
    print(json.dumps({"error": type(e).__name__, "message": e.msg, "lineno": e.lineno, "offset": e.offset}))
    sys.exit(0)


def codes(code):
    yield code
    for const in code.co_consts:
        if hasattr(const, "co_code"):
            yield from codes(const)


# Each definition's qualname as CPython compiles it, by its name and first line (a decorated
# definition's code starts at its first decorator).
QUALNAMES = {(c.co_name, c.co_firstlineno): c.co_qualname for c in codes(compile(tree, path, "exec", dont_inherit=True))}


CLASS_TABLES = {}


def scopes(table, real):
    for child in table.get_children():
        kind = getattr(child.get_type(), "value", child.get_type())
        if kind in ("function", "class"):
            if kind == "class":
                CLASS_TABLES[(child.get_name(), child.get_lineno())] = child
            yield (child.get_name(), child.get_lineno()), real == "class"
            yield from scopes(child, kind)
        else:
            # Type parameters, annotations, type aliases: the definitions in them are in the
            # scope around them.
            yield from scopes(child, real)


# Whether each definition, by its name and its `def` or `class` line, is in a class's scope.
IN_CLASS = dict(scopes(symtable.symtable(source, path, "exec"), "module"))
# The scopes of the code as written (plan 0686, task 17), from `symtable`: module, class and
# function scopes, each with its symbols and the scopes in it, in source order. The compiler's own
# scopes (annotation and type-parameter scopes) are folded into the scope around them, and the
# names the compiler makes (`.0`, `.format`, `__classdict__`, ...) are left out: eess-py's
# projection of CPython's table.
SCOPE_KINDS = ("module", "class", "function")
SYMBOL_FLAGS = ("parameter", "imported", "assigned", "referenced", "local", "global",
                "declared_global", "nonlocal", "free")
COMPILER_NAMES = {"__class__", "__classdict__", "__type_params__", "__conditional_annotations__"}


def scope_children(table):
    out = []
    for child in table.get_children():
        if getattr(child.get_type(), "value", child.get_type()) in SCOPE_KINDS:
            out.append(scope(child))
        else:
            out.extend(scope_children(child))
    return out


def scope(table):
    symbols = [
        {"name": symbol.get_name(), "flags": [f for f in SYMBOL_FLAGS if getattr(symbol, "is_" + f)()]}
        for symbol in sorted(table.get_symbols(), key=lambda symbol: symbol.get_name())
        if not symbol.get_name().startswith(".") and symbol.get_name() not in COMPILER_NAMES
    ]
    return {
        "kind": getattr(table.get_type(), "value", table.get_type()), "name": table.get_name(),
        "line": table.get_lineno(), "symbols": symbols, "children": scope_children(table),
    }


TOP = symtable.symtable(source, path, "exec")
SCOPES = scope(TOP)
LATE_NAMES = sys.version_info >= (3, 15)  # `<lambda>`, `<genexpr>` from 3.15


def table_kind(table):
    return getattr(table.get_type(), "value", table.get_type())


def find_table(table, name, line, used):
    # The scope of the code named `name` at `line` in `table`, through the compiler's own scopes.
    for child in table.get_children():
        kind = table_kind(child)
        if kind in SCOPE_KINDS:
            if child.get_name() == name and child.get_lineno() == line and child.get_id() not in used:
                used.add(child.get_id())
                return child
        else:
            found = find_table(child, name, line, used)
            if found is not None:
                return found
    return None


def lookup(table, name):
    try:
        return table.lookup(name)
    except KeyError:
        return None


def statements(body):
    # The statements of a scope's body, into its compound statements, not into what it defines.
    for stmt in body:
        yield stmt
        if isinstance(stmt, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            continue
        for field in ("body", "orelse", "finalbody"):
            yield from statements(getattr(stmt, field, []))
        for clause in getattr(stmt, "handlers", []) + getattr(stmt, "cases", []):
            yield from statements(clause.body)


def import_origins(body, name):
    origins = []
    for stmt in statements(body):
        if isinstance(stmt, ast.Import):
            for alias in stmt.names:
                first = alias.name.split(".")[0]
                if (alias.asname or first) == name:
                    origins.append(alias.name if alias.asname else first)
        elif isinstance(stmt, ast.ImportFrom):
            for alias in stmt.names:
                if alias.name != "*" and (alias.asname or alias.name) == name:
                    origins.append(f"{stmt.module}.{alias.name}" if stmt.level == 0 and stmt.module else None)
    return origins


STAR = any(isinstance(stmt, ast.ImportFrom) and any(a.name == "*" for a in stmt.names) for stmt in statements(tree.body))
TYPE_IGNORES = {ignore.lineno for ignore in ast.parse(data, path, type_comments=True).type_ignores}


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


def type_params(params):
    kinds = {"TypeVar": "typevar", "TypeVarTuple": "typevartuple", "ParamSpec": "paramspec"}
    out = []
    for param in params:
        bound = getattr(param, "bound", None)
        default = getattr(param, "default_value", None)
        out.append({
            "name": param.name, "kind": kinds[type(param).__name__],
            "bound": segment(bound) if bound is not None else None,
            "default": segment(default) if default is not None else None,
        })
    return out


def bound_names(target):
    if isinstance(target, ast.Name):
        return [target]
    if isinstance(target, (ast.Tuple, ast.List)):
        return [name for elt in target.elts for name in bound_names(elt)]
    if isinstance(target, ast.Starred):
        return bound_names(target.value)
    return []


def dotted(expr):
    return isinstance(expr, ast.Name) or (isinstance(expr, ast.Attribute) and dotted(expr.value))


def loaded_name(expr):
    if isinstance(expr, ast.Name):
        return isinstance(expr.ctx, ast.Load)
    return isinstance(expr, ast.Attribute) and isinstance(expr.ctx, ast.Load) and dotted(expr.value)


def dotted_parts(expr):
    if isinstance(expr, ast.Name):
        return [expr.id]
    if isinstance(expr, ast.Attribute):
        inner = dotted_parts(expr.value)
        return None if inner is None else inner + [expr.attr]
    return None


def is_constant(expr):
    if isinstance(expr, ast.Constant):
        return True
    if isinstance(expr, ast.UnaryOp) and isinstance(expr.op, (ast.USub, ast.UAdd)):
        operand = expr.operand
        return isinstance(operand, ast.Constant) and type(operand.value) in (int, float, complex)
    if isinstance(expr, ast.Tuple):
        return all(is_constant(elt) for elt in expr.elts)
    return False


def body_shape(body):
    rest = [
        stmt for stmt in body
        if not isinstance(stmt, ast.Pass)
        and not (isinstance(stmt, ast.Expr) and isinstance(stmt.value, ast.Constant)
                 and (isinstance(stmt.value.value, str) or stmt.value.value is Ellipsis))
    ]
    if not rest:
        return "pass"
    if len(rest) == 1:
        only = rest[0]
        if isinstance(only, ast.Continue):
            return "continue"
        if isinstance(only, ast.Break):
            return "break"
        if isinstance(only, ast.Return) and (only.value is None or is_constant(only.value)):
            return "return_constant"
    return None


def effects(nodes):
    raises = calls = False
    stack = list(nodes)
    while stack:
        node = stack.pop()
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef, ast.Lambda)):
            continue
        raises = raises or isinstance(node, ast.Raise)
        calls = calls or isinstance(node, ast.Call)
        stack.extend(ast.iter_child_nodes(node))
    return raises, calls


def item_of_all(expr):
    return isinstance(expr, ast.Subscript) and is_name(expr.value, "__all__")


def method_change(expr):
    if not (isinstance(expr, ast.Call) and isinstance(expr.func, ast.Attribute)):
        return None
    if not is_name(expr.func.value, "__all__"):
        return None
    method = expr.func.attr
    one = expr.args[0] if len(expr.args) == 1 and not expr.keywords else None
    if method == "extend" and one is not None:
        return "extend", string_list(one)
    if method == "append" and one is not None:
        if isinstance(one, ast.Constant) and isinstance(one.value, str):
            return "append", [one.value]
        return "append", None
    if method in ("extend", "append", "insert", "remove", "pop", "clear", "sort", "reverse"):
        return "other", None
    return None


def all_change(stmt):
    if isinstance(stmt, ast.Assign):
        if any(is_name(t, "__all__") for t in stmt.targets):
            return "=", string_list(stmt.value)
        if any(item_of_all(t) for t in stmt.targets):
            return "other", None
    if isinstance(stmt, ast.AnnAssign) and stmt.value is not None:
        if is_name(stmt.target, "__all__"):
            return "=", string_list(stmt.value)
        if item_of_all(stmt.target):
            return "other", None
    if isinstance(stmt, ast.AugAssign):
        if isinstance(stmt.op, ast.Add) and is_name(stmt.target, "__all__"):
            return "+=", string_list(stmt.value)
        if is_name(stmt.target, "__all__") or item_of_all(stmt.target):
            return "other", None
    if isinstance(stmt, ast.Delete) and any(is_name(t, "__all__") or item_of_all(t) for t in stmt.targets):
        return "other", None
    if isinstance(stmt, ast.ImportFrom) and any((a.asname or a.name) == "__all__" for a in stmt.names):
        return "other", None
    if isinstance(stmt, ast.Expr):
        return method_change(stmt.value)
    return None


class Facts:
    def __init__(self):
        self.imports, self.defs, self.calls, self.references, self.all = [], [], [], [], []
        self.variables, self.handlers, self.type_aliases = [], [], []
        # The classes around the statement, innermost last: each one's qualname and symbol table.
        self.classes = []
        # The kinds of the scopes around the statement, innermost last.
        self.kinds = []
        # The scopes of the code around, innermost last: each one's table and its node.
        self.tables = [(TOP, tree)]
        self.used_tables = set()
        self.type_checking = self.import_error = self.function = 0
        self.scope = []

    def context(self):
        return {
            "type_checking": self.type_checking > 0,
            "try_import_error": self.import_error > 0,
            "function": self.function > 0,
        }

    def qualname(self, stmt):
        first = min([d.lineno for d in stmt.decorator_list] + [stmt.lineno])
        return QUALNAMES[(stmt.name, first)]

    def body(self, stmts):
        for stmt in stmts:
            self.stmt(stmt)

    def variables_of(self, stmt):
        if isinstance(stmt, ast.Assign):
            targets, annotation, value = stmt.targets, None, True
        elif isinstance(stmt, ast.AnnAssign) and stmt.simple:
            targets, annotation, value = [stmt.target], segment(stmt.annotation), stmt.value is not None
        elif isinstance(stmt, ast.AnnAssign) and stmt.value is not None:
            # CPython keeps no annotation for a target in parentheses (`simple` 0).
            targets, annotation, value = [stmt.target], None, True
        else:
            return
        for target in targets:
            for name in bound_names(target):
                field = bool(self.classes) and not self.classes[-1][1].lookup(name.id).is_declared_global()
                self.variables.append({
                    "line": name.lineno, "col": name.col_offset, "name": name.id,
                    "qualname": f"{self.classes[-1][0]}.{name.id}" if field else name.id,
                    "annotation": annotation, "has_value": value, "in_class": field,
                })

    def handlers_of(self, stmt):
        for handler in stmt.handlers:
            raises, calls = effects(handler.body)
            self.handlers.append({
                "line": handler.lineno, "col": handler.col_offset,
                "type": segment(handler.type) if handler.type is not None else None,
                "name": handler.name, "star": not isinstance(stmt, ast.Try),
                "catches": [] if handler.type is None else [
                    dotted_parts(t) for t in (handler.type.elts if isinstance(handler.type, ast.Tuple) else [handler.type])
                ],
                "body": body_shape(handler.body), "raises": raises, "calls": calls,
            })

    def stmt(self, stmt):
        if not self.kinds or self.kinds[-1] == "class":
            self.variables_of(stmt)
        if isinstance(stmt, (ast.Try, getattr(ast, "TryStar", ast.Try))):
            self.handlers_of(stmt)
        if isinstance(stmt, ast.TypeAlias):
            self.type_aliases.append({
                "line": stmt.lineno, "col": stmt.col_offset, "name": segment(stmt.name),
                "type_params": type_params(stmt.type_params), "value": segment(stmt.value),
            })
        if self.function == 0 and not self.scope:
            change = all_change(stmt)
            if change is not None:
                self.all.append({"line": stmt.lineno, "op": change[0], "names": change[1]})
        if isinstance(stmt, ast.Import):
            for alias in stmt.names:
                self.imports.append({
                    "line": alias.lineno, "kind": "import", "module": alias.name, "level": 0,
                    "name": None, "asname": alias.asname,
                    "lazy": bool(getattr(stmt, "is_lazy", False)), **self.context(),
                })
        elif isinstance(stmt, ast.ImportFrom):
            for alias in stmt.names:
                self.imports.append({
                    "line": alias.lineno, "kind": "from", "module": stmt.module, "level": stmt.level,
                    "name": alias.name, "asname": alias.asname,
                    "lazy": bool(getattr(stmt, "is_lazy", False)), **self.context(),
                })
        elif isinstance(stmt, (ast.FunctionDef, ast.AsyncFunctionDef)):
            self.function_def(stmt)
        elif isinstance(stmt, ast.ClassDef):
            self.class_def(stmt)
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
        elif isinstance(stmt, ast.AugAssign) and dotted(stmt.target):
            # An augmented assignment reads its target.
            self.reference(stmt.target)
            self.node(stmt.value)
        else:
            self.children(stmt)

    def reference(self, node):
        parts = dotted_parts(node)
        self.references.append({
            "line": node.lineno, "col": node.col_offset, "name": segment(node), "parts": parts,
            **self.resolution(parts),
        })

    def resolution(self, parts):
        # What the dotted name `parts` names, its first name resolved by CPython's table for the
        # scope it is in (task 19).
        scope = "/".join(table.get_name() for table, _ in self.tables)
        if not parts:
            return {"scope": scope, "qualified": None, "declined": None}
        origin = self.origin(parts[0])
        qualified, declined = None, None
        if origin[0] == "import":
            qualified = ".".join([origin[1]] + parts[1:])
        elif origin[0] == "unbound":
            qualified = ".".join(parts)
        elif origin[0] == "receiver" and len(parts) > 1:
            declined = "instance-attribute"
        elif origin[0] == "declined":
            declined = origin[1]
        return {"scope": scope, "qualified": qualified, "declined": declined}

    def origin(self, name):
        here, _ = self.tables[-1]
        binder = None
        if table_kind(here) == "module":
            binder = self.tables[-1]
        else:
            symbol = lookup(here, name)
            if symbol is not None and symbol.is_free():
                for table, node in reversed(self.tables[:-1]):
                    found = lookup(table, name)
                    if table_kind(table) != "class" and found is not None and found.is_local():
                        binder = (table, node)
                        break
                if binder is None:
                    return ("local",)
            elif symbol is not None and symbol.is_local():
                binder = self.tables[-1]
            else:
                binder = self.tables[0]
        table, node = binder
        symbol = lookup(table, name)
        if symbol is None or not (symbol.is_imported() or symbol.is_assigned() or symbol.is_parameter()):
            return ("declined", "star-import") if STAR else ("unbound",)
        if symbol.is_imported() and not symbol.is_assigned() and not symbol.is_parameter():
            origins = set(import_origins(node.body, name))
            if len(origins) == 1 and None not in origins:
                return ("import", origins.pop())
            if None in origins:
                return ("declined", "relative-import")
            return ("declined", "imported-twice")
        if symbol.is_parameter() and isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            index = [t for t, _ in self.tables].index(table)
            first = (node.args.posonlyargs + node.args.args)[:1]
            if index > 0 and table_kind(self.tables[index - 1][0]) == "class" and first and first[0].arg == name:
                return ("receiver",)
        return ("local",)

    def enter(self, name, line, node, walk):
        table = find_table(self.tables[-1][0], name, line, self.used_tables)
        self.tables.append((table, node))
        walk()
        self.tables.pop()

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

    def function_def(self, stmt):
        self.defs.append({
            "line": stmt.lineno, "name": stmt.name, "qualname": self.qualname(stmt),
            "in_class": IN_CLASS[(stmt.name, stmt.lineno)], "decorators": [segment(d) for d in stmt.decorator_list],
            "type_params": type_params(getattr(stmt, "type_params", [])), "kind": "function", "async": isinstance(stmt, ast.AsyncFunctionDef),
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
        self.scope.append(stmt.name)
        self.kinds.append("function")
        self.function += 1
        self.enter(stmt.name, stmt.lineno, stmt, lambda: self.body(stmt.body))
        self.function -= 1
        self.kinds.pop()
        self.scope.pop()

    def class_def(self, stmt):
        items = [((b.lineno, b.col_offset), segment(b)) for b in stmt.bases]
        for keyword in stmt.keywords:
            value = segment(keyword.value)
            text = f"{keyword.arg}={value}" if keyword.arg is not None else f"**{value}"
            items.append(((keyword.lineno, keyword.col_offset), text))
        items.sort(key=lambda item: item[0])
        self.defs.append({
            "line": stmt.lineno, "name": stmt.name, "qualname": self.qualname(stmt),
            "in_class": IN_CLASS[(stmt.name, stmt.lineno)], "decorators": [segment(d) for d in stmt.decorator_list],
            "type_params": type_params(getattr(stmt, "type_params", [])), "kind": "class", "bases": [text for _, text in items],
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
        self.classes.append((self.qualname(stmt), CLASS_TABLES[(stmt.name, stmt.lineno)]))
        self.kinds.append("class")
        self.enter(stmt.name, stmt.lineno, stmt, lambda: self.body(stmt.body))
        self.kinds.pop()
        self.classes.pop()
        self.scope.pop()

    def node(self, node):
        if isinstance(node, ast.stmt):
            self.stmt(node)
            return
        if isinstance(node, ast.Call):
            parts = dotted_parts(node.func)
            self.calls.append({
                "line": node.lineno, "col": node.col_offset, "callee": segment(node.func), "parts": parts,
                **self.resolution(parts),
            })
        if isinstance(node, ast.Lambda):
            for default in node.args.defaults + [d for d in node.args.kw_defaults if d is not None]:
                self.node(default)
            self.enter("<lambda>" if LATE_NAMES else "lambda", node.lineno, node, lambda: self.node(node.body))
            return
        if isinstance(node, ast.GeneratorExp):
            self.node(node.generators[0].iter)
            def inside():
                for at, clause in enumerate(node.generators):
                    self.node(clause.target)
                    if at > 0:
                        self.node(clause.iter)
                    for condition in clause.ifs:
                        self.node(condition)
                self.node(node.elt)
            self.enter("<genexpr>" if LATE_NAMES else "genexpr", node.lineno, node, inside)
            return
        if loaded_name(node):
            # A dotted name holds nothing else to read.
            self.reference(node)
            return
        self.children(node)

    def children(self, node):
        for child in ast.iter_child_nodes(node):
            self.node(child)


facts = Facts()
facts.body(tree.body)
# Calls in source order; two that start at one place (`f()()`) stay in the walk's order, the one
# around the other first.
facts.calls.sort(key=lambda call: (call["line"], call["col"]))
facts.references.sort(key=lambda reference: (reference["line"], reference["col"]))
facts.handlers.sort(key=lambda handler: (handler["line"], handler["col"]))
comments = []
# `newline=""` keeps a lone carriage return a line end, as CPython's tokenizer reads the file.
for token in tokenize.generate_tokens(io.StringIO(source, newline="").readline):
    if token.type != tokenize.COMMENT:
        continue
    if token.start[0] in TYPE_IGNORES:
        kind = "type_ignore"
    elif "eess-exclude" in token.string:
        kind = "eess_exclude"
    else:
        continue
    comments.append({"line": token.start[0], "kind": kind, "text": token.string})
print(json.dumps({
    "imports": facts.imports, "defs": facts.defs, "type_aliases": facts.type_aliases,
    "variables": facts.variables, "calls": facts.calls,
    "references": facts.references, "handlers": facts.handlers, "all": facts.all, "scopes": SCOPES,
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
