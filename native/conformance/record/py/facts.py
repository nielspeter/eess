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
import ast, dis, io, json, re, symtable, sys, tokenize

path = sys.argv[1]
with open(path, "rb") as f:
    data = f.read()
# Decoded as CPython decodes it: its encoding cookie, else UTF-8 (a byte-order mark not part of the
# source; `col_offset` counts after it).
try:
    source = data.decode(tokenize.detect_encoding(io.BytesIO(data).readline)[0])
except (SyntaxError, UnicodeDecodeError) as e:
    # An encoding CPython does not know, or a source its encoding cannot decode: refused.
    print(json.dumps({"error": "SyntaxError", "message": str(e), "lineno": getattr(e, "lineno", None), "offset": getattr(e, "offset", None)}))
    sys.exit(0)
try:
    tree = ast.parse(data, path)
except SyntaxError as e:
    # Syntax this version does not have (`lazy import` before 3.15): no facts, its answer.
    print(json.dumps({"error": type(e).__name__, "message": e.msg, "lineno": e.lineno, "offset": e.offset}))
    sys.exit(0)
if b"\0" in data:
    # CPython's tokenizer refuses a NUL byte (3.12 on) where `ast.parse` takes one: refused.
    print(json.dumps({"error": "SyntaxError", "message": "source code cannot contain null bytes", "lineno": None, "offset": None}))
    sys.exit(0)


def codes(code):
    yield code
    for const in code.co_consts:
        if hasattr(const, "co_code"):
            yield from codes(const)


# Each definition's qualname as CPython compiles it, by its name and first line (a decorated
# definition's code starts at its first decorator).
try:
    CODE = compile(tree, path, "exec", dont_inherit=True)
except SyntaxError as e:
    # Refused when compiled though `ast.parse` takes it (an `import *` in a function, a misplaced
    # `lazy` import): this version's answer, no facts.
    print(json.dumps({"error": type(e).__name__, "message": e.msg, "lineno": e.lineno, "offset": e.offset}))
    sys.exit(0)
# The code around comes before the code in it: a class's own wins over a type alias of its name in it.
QUALNAMES = {}
for code in codes(CODE):
    QUALNAMES.setdefault((code.co_name, code.co_firstlineno), code.co_qualname)

# How CPython looks up each name the code reads or binds (spike 0693): the compiled code's
# instruction at the name's own line and column, never run. Where two code objects hold one there,
# the innermost is the name's own: from 3.13 the code around loads a name it closes a lazy scope
# over (a type parameter's default) at that place too. Two neighbouring local loads or stores fused
# into one instruction (3.13 on) carry the first name's place; the second is a plain local of that
# code, on that line. A name in a class may be compiled mangled (`__x` as `_C__x`).
LOOKUP_KINDS = (
    ("LOAD_FROM_DICT_OR_DEREF", "class_or_free"), ("LOAD_FROM_DICT_OR_GLOBALS", "class_or_global"),
    ("_FAST", "fast"), ("_DEREF", "deref"), ("_GLOBAL", "global"), ("_NAME", "name"),
)
LOOKUPS, FUSED_CODES, CODES_BY_NAME, CODE_PLACES = {}, {}, {}, {}
# From 3.15 an import's instruction says whether it is made at once (its second bit, `+ eager`) whatever `__lazy_modules__`
# lists, by where the statement is and, for `import a, b`, the module. One compiled twice (a `finally`) is
# where either is.
EAGER = {}


def read_lookups(code, depth):
    CODES_BY_NAME.setdefault((code.co_name, code.co_firstlineno), []).append(code)
    for ins in dis.get_instructions(code):
        if ins.opname == "IMPORT_NAME" and sys.version_info >= (3, 15):
            place, made_at_once = (ins.positions.lineno, ins.positions.col_offset), bool(ins.arg & 2)
            for name in (ins.argval, None):
                EAGER[(*place, name)] = EAGER.get((*place, name), False) or made_at_once
        if ins.opname.startswith("IMPORT") or ins.opname.endswith(("_AND_CLEAR", "_MAYBE_NULL")):
            continue
        if not ins.positions or ins.positions.lineno is None:
            continue
        kind = next((k for marker, k in LOOKUP_KINDS if marker in ins.opname), None)
        if kind is None or "ATTR" in ins.opname:
            continue
        names = ins.argval if isinstance(ins.argval, tuple) else (ins.argval,)
        if not all(isinstance(name, str) for name in names) or names[0].startswith("."):
            continue
        if kind == "deref":
            kind = "free" if names[0] in code.co_freevars else "cell"
        LOOKUPS.setdefault((ins.positions.lineno, ins.positions.col_offset), []).append((names[0], kind, code, depth))
        CODE_PLACES.setdefault(id(code), set()).add((ins.positions.lineno, ins.positions.col_offset))
        for name in names[1:]:
            FUSED_CODES.setdefault(name, []).append((code, ins.positions.lineno))
    for const in code.co_consts:
        if hasattr(const, "co_code"):
            read_lookups(const, depth + 1)


read_lookups(CODE, 0)


def lookup_of(node, own_codes, local_here=False):
    # How CPython looks up `node`, a name, and the code it is compiled in; `(None, None)` where
    # the compiler left no instruction for it. `own_codes`: the code of the scope it is written in.
    found = LOOKUPS.get((node.lineno, node.col_offset), [])
    named = [f for f in found if f[0] == node.id] or [
        f for f in found if node.id.startswith("__") and f[0].startswith("_") and f[0].endswith(node.id)
    ]
    if named:
        _, kind, code, _ = max(named, key=lambda f: f[3])
        return kind, code
    # A fused load or store-and-load: the second name is a plain local of the code that fuses it,
    # placed by the first (on its line, which can be another). A name in a function body's
    # annotation is never compiled, whatever its code fuses; one in another annotation can be in a
    # scope of the compiler's own; any other name only in its own scope's code.
    if (node.lineno, node.col_offset) in BODY_ANNOTATION_NAMES:
        return None, None
    spans = ANNOTATION_SPANS.get((node.lineno, node.col_offset))
    for code, line in FUSED_CODES.get(node.id, []):
        # Outside annotations: a plain local of its own scope's code, on the fused instruction's
        # line or, for a comprehension's variable or a function's local, on another.
        own = any(code is own for own in own_codes)
        if spans is None and own and (line == node.lineno or local_here):
            return "fast", code
        # In an annotation: only a code that compiled it (under `from __future__ import
        # annotations` none does), as its instructions inside the annotation show.
        if spans is not None and not FUTURE_ANNOTATIONS:
            (start, end), _ = spans
            if any(start <= place < end for place in CODE_PLACES.get(id(code), ())):
                return "fast", code
    return None, None


# The names in annotations: where CPython compiles none, a name has no lookup by rule. Any other
# name with no instruction is in code the compiler removed (after a `return`, under `if False:`).
ANNOTATION_NAMES = set()
# The names in a function body's annotated assignments: never compiled, on any version.
BODY_ANNOTATION_NAMES = set()


def body_annotations(stmts):
    # The annotated assignments of a function's body, into its compound statements, not into what
    # it defines.
    for stmt in stmts:
        if isinstance(stmt, ast.AnnAssign):
            yield stmt
        if isinstance(stmt, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            continue
        for field in ("body", "orelse", "finalbody"):
            yield from body_annotations(getattr(stmt, field, []))
        for clause in getattr(stmt, "handlers", []) + getattr(stmt, "cases", []):
            yield from body_annotations(clause.body)


for function in ast.walk(tree):
    if isinstance(function, (ast.FunctionDef, ast.AsyncFunctionDef)):
        for stmt in body_annotations(function.body):
            BODY_ANNOTATION_NAMES.update(
                (n.lineno, n.col_offset) for n in ast.walk(stmt.annotation) if isinstance(n, ast.Name))
for node in ast.walk(tree):
    annotations = []
    if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
        annotations = [a.annotation for a in node.args.posonlyargs + node.args.args + node.args.kwonlyargs if a.annotation]
        annotations += [a.annotation for a in (node.args.vararg, node.args.kwarg) if a is not None and a.annotation]
        annotations += [node.returns] if node.returns is not None else []
    elif isinstance(node, ast.AnnAssign):
        annotations = [node.annotation]
    for annotation in annotations:
        ANNOTATION_NAMES.update((n.lineno, n.col_offset) for n in ast.walk(annotation) if isinstance(n, ast.Name))
REMOVED = []
# Whether the module reads annotations as strings, as its compiled code says.
FUTURE_ANNOTATIONS = bool(CODE.co_flags & __import__("__future__").annotations.compiler_flag)
# Where each annotation is, and where any instruction is: an annotation the compiler compiled has an
# instruction inside it, and a name of it with none was folded away (`2 or x`, `a if True else b`).
ANNOTATION_SPANS = {}
for node in ast.walk(tree):
    annotations = []
    if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
        annotations = [a.annotation for a in node.args.posonlyargs + node.args.args + node.args.kwonlyargs if a.annotation]
        annotations += [a.annotation for a in (node.args.vararg, node.args.kwarg) if a is not None and a.annotation]
        annotations += [node.returns] if node.returns is not None else []
    elif isinstance(node, ast.AnnAssign):
        annotations = [node.annotation]
    statement = ((node.lineno, node.col_offset), (node.end_lineno, node.end_col_offset)) if annotations else None
    for annotation in annotations:
        span = ((annotation.lineno, annotation.col_offset), (annotation.end_lineno, annotation.end_col_offset))
        for n in ast.walk(annotation):
            if isinstance(n, ast.Name):
                ANNOTATION_SPANS[(n.lineno, n.col_offset)] = (span, statement)
INSTRUCTION_PLACES = sorted(LOOKUPS) + sorted(
    (ins.positions.lineno, ins.positions.col_offset)
    for code in codes(CODE) for ins in dis.get_instructions(code)
    if ins.positions and ins.positions.lineno is not None and ins.positions.col_offset is not None
)


def removed(name):
    # Whether a name with no instruction is in code the compiler removed: not in an annotation; in
    # one the compiler compiled, folding the name away; or in one whose statement compiled nothing
    # (under `if False:`; a function's `x: int` compiles nothing either, and its names have no lookup).
    spans = ANNOTATION_SPANS.get((name.lineno, name.col_offset))
    if spans is None:
        return True
    (start, end), (statement_start, statement_end) = spans
    within = lambda a, b: any(a <= place < b for place in INSTRUCTION_PLACES)
    # Under `from __future__ import annotations` an annotation is its string constant, at its own
    # place: never evaluated, never folded.
    folded = not FUTURE_ANNOTATIONS and within(start, end)
    return folded or not within(statement_start, statement_end)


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


def mangle(name, private):
    # `name` as the table of a scope in the class `private` holds it: `__x` is `_C__x`.
    if private is None or len(name) < 3 or not name.startswith("__") or name.endswith("__") or "." in name:
        return name
    stripped = private.lstrip("_")
    return f"_{stripped}{name}" if stripped else name


def import_origins(body, name, private=None, global_too=True):
    key = (id(body), name, private, global_too)
    if key not in IMPORT_CACHE:
        IMPORT_CACHE[key] = read_import_origins(body, name, private, global_too)
    return list(IMPORT_CACHE[key])


# Each scope's imports of a name, read once per file: a module's statements are walked for each
# name, not for each read of it.
IMPORT_CACHE = {}


def read_import_origins(body, name, private, global_too):
    # What the imports in `body`, a scope's in the class `private`, bind `name` to, `name` as the
    # table holds it, each with its alias. An import under `global` or `nonlocal` binds another
    # scope's name, and is left to it.
    declared = {n for stmt in statements(body) if isinstance(stmt, (ast.Global, ast.Nonlocal)) for n in stmt.names}
    if not global_too and any(mangle(n, private) == name for n in declared):
        return []
    origins = []
    for stmt in statements(body):
        if isinstance(stmt, ast.Import):
            for alias in stmt.names:
                first = alias.name.split(".")[0]
                if mangle(alias.asname or first, private) == name:
                    origins.append((alias.name if alias.asname else first, alias))
        elif isinstance(stmt, ast.ImportFrom):
            for alias in stmt.names:
                if alias.name != "*" and mangle(alias.asname or alias.name, private) == name:
                    origins.append((f"{stmt.module}.{alias.name}" if stmt.level == 0 and stmt.module else None, alias))
    return origins


def scope_bodies(node):
    # The functions and classes defined in `node`'s body, at any depth, read once per node.
    if id(node) not in SCOPE_BODIES:
        SCOPE_BODIES[id(node)] = [
            child for child in ast.walk(node)
            if child is not node and isinstance(child, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef))
        ]
    return SCOPE_BODIES[id(node)]


SCOPE_BODIES = {}


def nonlocal_import_origins(function, name):
    key = (id(function), name)
    if key not in NONLOCAL_CACHE:
        NONLOCAL_CACHE[key] = read_nonlocal_import_origins(function, name)
    return list(NONLOCAL_CACHE[key])


NONLOCAL_CACHE = {}


def read_nonlocal_import_origins(function, name):
    # The imports in functions inside `function` that declare `name` nonlocal, binding its name.
    found = []
    for inner in scope_bodies(function):
        if isinstance(inner, ast.ClassDef):
            continue
        body = list(statements(inner.body))
        if any(isinstance(stmt, ast.Nonlocal) and name in stmt.names for stmt in body):
            found.extend(import_origins(inner.body, name))
    return found


DEFINITIONS = (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)


def has_ended(stmt, place):
    return (stmt.end_lineno, stmt.end_col_offset) <= place


def unbinds(stmt, wanted, private):
    # Whether a statement of a class's body unbinds the name, at any depth in it: a `del`, or the end of an `except … as`.
    for each in statements([stmt]):
        names = [clause.name for clause in getattr(each, "handlers", []) if clause.name]
        if isinstance(each, ast.Delete):
            names += [name.id for target in each.targets for name in ast.walk(target) if isinstance(name, ast.Name) and isinstance(name.ctx, ast.Del)]
        if wanted in {mangle(name, private) for name in names}:
            return True
    return False


def settled(binder, wanted, place):
    # Whether a statement directly in a class's body has bound the name before `place`: one in an `if`, a loop or a `try` may
    # not have run. From the first statement on that may unbind it, what is around the class may be read again; from its start,
    # for a loop comes back to what is above the `del`.
    _, node = binder
    if not isinstance(node, ast.ClassDef):
        return False
    if any(isinstance(stmt, (ast.Global, ast.Nonlocal)) and wanted in {mangle(name, node.name) for name in stmt.names} for stmt in statements(node.body)):
        return False
    if any((stmt.lineno, stmt.col_offset) <= place and unbinds(stmt, wanted, node.name) for stmt in node.body):
        return False
    for stmt in node.body:
        if isinstance(stmt, DEFINITIONS):
            names = [stmt.name]
        elif isinstance(stmt, (ast.Import, ast.ImportFrom)):
            names = [(alias.asname or alias.name).partition(".")[0] for alias in stmt.names]
        elif isinstance(stmt, ast.Assign) or isinstance(stmt, ast.AnnAssign) and stmt.value is not None:
            targets = stmt.targets if isinstance(stmt, ast.Assign) else [stmt.target]
            names = [each.id for target in targets for each in ast.walk(target) if isinstance(each, ast.Name) and isinstance(each.ctx, ast.Store)]
        else:
            continue
        if has_ended(stmt, place) and wanted in {mangle(name, node.name) for name in names}:
            return True
    return False


def binds_in(table, name):
    found = lookup(table, name)
    return found is not None and (found.is_imported() or found.is_assigned() or found.is_parameter())


def origin_of(imported):
    origins = {origin for origin, _ in imported}
    if None in origins:
        return ("declined", "relative-import")
    if len(origins) == 1:
        return ("import", origins.pop())
    return ("declined", "imported-twice")


def global_import_origins(name):
    if name not in GLOBAL_CACHE:
        GLOBAL_CACHE[name] = read_global_import_origins(name)
    return list(GLOBAL_CACHE[name])


GLOBAL_CACHE = {}


def read_global_import_origins(name):
    # The imports that bind `name` in functions and classes that declare it global.
    found = []
    for scope in scope_bodies(tree):
        body = list(statements(scope.body))
        if any(isinstance(stmt, ast.Global) and name in stmt.names for stmt in body):
            found.extend(import_origins(scope.body, name))
    return found


# What an assignment gives a name whose value no name says: what a call gives, an item, one of a `for`'s.
OTHER = "other"
# What is no one name's and holds what others may name: a tuple, a parameter's value, what is added to a name.
VALUE = "value"
LITERALS = (ast.Constant, ast.JoinedStr, ast.List, ast.Tuple, ast.Set, ast.Dict, ast.ListComp, ast.SetComp, ast.DictComp,
            ast.GeneratorExp, ast.Lambda, getattr(ast, "TemplateStr", ast.JoinedStr))


def given(value):
    # What a name is given by the assignment of `value`: the name whose value it takes, `OTHER`, or nothing for a literal.
    if value is None:
        return [OTHER]
    if isinstance(value, ast.NamedExpr):
        return given(value.value)
    if loaded_name(value):
        return [value]
    if isinstance(value, ast.Tuple) and value.elts:
        return [VALUE]
    if isinstance(value, ast.Call) and loaded_name(value.func):
        # What a call of a dotted name gives: the call, which may be one that imports a module by name (bug 1009).
        return [("held", value)]
    return [] if isinstance(value, LITERALS) else [OTHER]


def assignments(target, value):
    # Each name `target` binds, with what it is given of `value`: a tuple's or a list's one by one, where both are one.
    if isinstance(target, ast.Name):
        return [(target.id, each) for each in given(value)]
    if not isinstance(target, (ast.Tuple, ast.List)):
        return [(name.id, OTHER) for name in bound_names(target)]
    values = value.elts if isinstance(value, (ast.Tuple, ast.List)) else []
    paired = len(values) == len(target.elts) and not any(isinstance(each, ast.Starred) for each in [*target.elts, *values])
    return [pair for at, each in enumerate(target.elts) for pair in assignments(each, values[at] if paired else None)]


def expressions(node):
    # The expressions of a statement that run in its scope: not the statements in it, nor what a function it defines does.
    for field, value in ast.iter_fields(node):
        if isinstance(node, ast.Lambda) and field == "body":
            continue
        for child in value if isinstance(value, list) else [value]:
            if isinstance(child, ast.AST) and not isinstance(child, ast.stmt):
                yield child
                if not isinstance(child, (ast.ExceptHandler, ast.match_case)):
                    yield from expressions(child)
                else:
                    yield from (each for each in expressions(child))


ASSIGNED = {}


def assigned_in(node, name, private, global_too=True):
    # What the assignments in the scope of `node` give `name`, as its table holds it; those of a name it declares
    # `global` or `nonlocal` are another scope's.
    if id(node) not in ASSIGNED:
        # A comprehension gives its own names nothing: a `:=` in it is the scope's around it.
        body, found = node.body if isinstance(getattr(node, "body", None), list) else [], []
        for stmt in statements(body):
            if isinstance(stmt, ast.Assign):
                found += [pair for target in stmt.targets for pair in assignments(target, stmt.value)]
            elif isinstance(stmt, ast.AnnAssign) and stmt.value is not None:
                found += assignments(stmt.target, stmt.value)
            elif isinstance(stmt, ast.AugAssign) and isinstance(stmt.target, ast.Name):
                found.append((stmt.target.id, VALUE))
            elif isinstance(stmt, (ast.For, ast.AsyncFor)):
                found += assignments(stmt.target, None)
            elif isinstance(stmt, (ast.With, ast.AsyncWith)):
                found += [pair for item in stmt.items if item.optional_vars is not None for pair in assignments(item.optional_vars, None)]
        inside = [each for stmt in statements(body) for each in expressions(stmt)] or ([node.body, *expressions(node.body)] if isinstance(node, ast.Lambda) else [])
        for each in inside:
            if isinstance(each, ast.NamedExpr):
                found += assignments(each.target, each.value)
            for held in (getattr(each, "name", None), getattr(each, "rest", None)) if isinstance(each, ast.pattern) else ():
                found += [(held, OTHER)] if held else []
        declared = {n for stmt in statements(body) if isinstance(stmt, (ast.Global, ast.Nonlocal)) for n in stmt.names}
        ASSIGNED[id(node)] = found, declared
    found, declared = ASSIGNED[id(node)]
    if not global_too and any(mangle(n, private) == name for n in declared):
        return []
    return [value for bound, value in found if mangle(bound, private) == name]


def assigned_elsewhere(function, name, kind):
    # What functions inside `function` that declare `name` `global` or `nonlocal` (`kind`) give it.
    found = []
    for inner in scope_bodies(function):
        if kind is ast.Nonlocal and isinstance(inner, ast.ClassDef):
            continue
        if any(isinstance(stmt, kind) and name in stmt.names for stmt in statements(inner.body)):
            found += assigned_in(inner, name, None)
    return found


STAR = any(isinstance(stmt, ast.ImportFrom) and any(a.name == "*" for a in stmt.names) for stmt in statements(tree.body))
# Which comments are `type: ignore`, as CPython's parser with type comments reads them. A type
# comment it cannot read (`# type: int  # error` on an annotated assignment) stops that parse: the
# comment of the line it stops at is blanked and the parse read again, and only those lines' comments
# are not CPython's to classify (`type_ignores_unknown`, by line).
TYPE_IGNORES, UNKNOWN_TYPE_COMMENTS = None, []
typed = source.splitlines(keepends=True)
for _ in range(len(typed) + 1):
    try:
        TYPE_IGNORES = {ignore.lineno for ignore in ast.parse("".join(typed), path, type_comments=True).type_ignores}
        break
    except SyntaxError as e:
        if not e.lineno or e.lineno in UNKNOWN_TYPE_COMMENTS or e.lineno > len(typed):
            break
        UNKNOWN_TYPE_COMMENTS.append(e.lineno)
        # The comment by its token: a `#` in a string is none.
        at = [t.start[1] for t in tokenize.generate_tokens(io.StringIO(source, newline="").readline)
              if t.type == tokenize.COMMENT and t.start[0] == e.lineno]
        if not at:
            break
        typed[e.lineno - 1] = typed[e.lineno - 1][:at[0]] + "\n"


# The source's lines with their ends, split as `ast.get_source_segment` splits them (at `\n`, `\r`
# and `\r\n` only), once: that function splits the whole source again on each call.
LINES = io.StringIO(source, newline="").readlines()


def segment(node):
    # `ast.get_source_segment(source, node)`, over `LINES`: columns are bytes of UTF-8.
    if getattr(node, "end_lineno", None) is None or getattr(node, "end_col_offset", None) is None:
        return None
    first, last = node.lineno - 1, node.end_lineno - 1
    if first == last:
        return LINES[first].encode()[node.col_offset:node.end_col_offset].decode()
    head = LINES[first].encode()[node.col_offset:].decode()
    tail = LINES[last].encode()[:node.end_col_offset].decode()
    return "".join([head, *LINES[first + 1:last], tail])


def arguments(call):
    # What a call is given, in the order written, which `args` then `keywords` is not where a `*` follows a keyword.
    given = [(arg, None, "var-positional", arg.value) if isinstance(arg, ast.Starred) else (arg, None, "positional", arg) for arg in call.args]
    given += [(keyword, keyword.arg, "keyword" if keyword.arg is not None else "var-keyword", keyword.value) for keyword in call.keywords]
    given.sort(key=lambda one: (one[0].lineno, one[0].col_offset))
    return [{"name": name, "kind": kind, "value": segment(value)} for _, name, kind, value in given]


def is_name(expr, name):
    return isinstance(expr, ast.Name) and expr.id == name


def string_list(expr, of):
    # pytest parts a text at its commas (`_pytest/config/__init__.py`, `_get_plugin_specs_as_list`).
    if of == "pytest_plugins" and isinstance(expr, ast.Constant) and isinstance(expr.value, str):
        return expr.value.split(",")
    # Python asks of `__lazy_modules__` only whether it holds a name, so a set is one too.
    if not isinstance(expr, (ast.List, ast.Tuple) + ((ast.Set,) if of == "__lazy_modules__" else ())):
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


def first_name(expr):
    while isinstance(expr, ast.Attribute):
        expr = expr.value
    return expr


def dotted(expr):
    return isinstance(expr, ast.Name) or (isinstance(expr, ast.Attribute) and dotted(expr.value))


def loaded_name(expr):
    if isinstance(expr, ast.Name):
        return isinstance(expr.ctx, ast.Load)
    return isinstance(expr, ast.Attribute) and isinstance(expr.ctx, ast.Load) and (dotted(expr.value) or taken_of_a_call(expr) is not None)


def taken_of_a_call(expr):
    # The call of a dotted name that `expr` takes something of, in the call's own expression: `__import__("os")` in
    # `__import__("os").system`, and in `__import__("os").path.join` (bug 1012).
    while isinstance(expr, ast.Attribute):
        expr = expr.value
        if isinstance(expr, ast.Call):
            return expr if dotted(expr.func) else None
    return None


def dotted_parts(expr):
    if isinstance(expr, ast.Name):
        return [expr.id]
    if isinstance(expr, ast.Attribute):
        if isinstance(expr.value, ast.Call) and dotted(expr.value.func):
            # What is taken of a call of a dotted name is a name of what the call returns: the callee's last name and `()`
            # stand for that, which no scope binds.
            return [getattr(expr.value.func, "id", getattr(expr.value.func, "attr", "")) + "()", expr.attr]
        inner = dotted_parts(expr.value)
        return None if inner is None else inner + [expr.attr]
    return None


def decorator_name(expr):
    # The dotted name left once a decorator's calls are taken off, where its reference is.
    while isinstance(expr, ast.Call):
        expr = expr.func
    # What is taken of a call is none here: of a decorator and of what a handler catches a rule says that it is no name; a class's
    # base and what makes a variable are read as any expression is.
    parts = dotted_parts(expr) if taken_of_a_call(expr) is None else None
    return None if parts is None else {"line": expr.lineno, "col": expr.col_offset, "parts": parts}


def base_name(expr):
    # The class that `Repository[Order]` gives type arguments is its base: what `types.get_original_bases` has as its `__origin__`.
    while isinstance(expr, ast.Subscript):
        expr = expr.value
    return decorator_name(expr) if dotted_parts(expr) else None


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


def effects(nodes, caught):
    # What the statements of a handler do as they run, where `caught` is the name of the exception: whether one raises (an
    # `assert` may), one calls, or one reads the exception. Not what a function or a lambda defined there does when it runs.
    raises = calls = uses = False
    stack = list(nodes)
    while stack:
        node = stack.pop()
        if isinstance(node, ast.Lambda):
            continue
        calls = calls or isinstance(node, ast.Call) or bool(getattr(node, "decorator_list", []))
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            stack.extend([*node.decorator_list, *node.args.defaults, *filter(None, node.args.kw_defaults)])
            continue
        raises = raises or isinstance(node, (ast.Raise, ast.Assert))
        uses = uses or isinstance(node, ast.Name) and node.id == caught and isinstance(node.ctx, ast.Load)
        stack.extend(ast.iter_child_nodes(node))
    return {"raises": raises, "calls": calls, "uses": uses}


def item_of(expr, of):
    return isinstance(expr, ast.Subscript) and is_name(expr.value, of)


def method_change(expr, of):
    if not (isinstance(expr, ast.Call) and isinstance(expr.func, ast.Attribute)):
        return None
    if not is_name(expr.func.value, of):
        return None
    method = expr.func.attr
    one = expr.args[0] if len(expr.args) == 1 and not expr.keywords else None
    if method == "extend" and one is not None:
        return "extend", string_list(one, of)
    if method == "append" and one is not None:
        if isinstance(one, ast.Constant) and isinstance(one.value, str):
            return "append", [one.value]
        return "append", None
    if method in ("extend", "append", "insert", "remove", "pop", "clear", "sort", "reverse"):
        return "other", None
    return None


def list_change(stmt, of):
    if isinstance(stmt, ast.Assign):
        if any(is_name(t, of) for t in stmt.targets):
            return "=", string_list(stmt.value, of)
        if any(item_of(t, of) for t in stmt.targets):
            return "other", None
    if isinstance(stmt, ast.AnnAssign) and stmt.value is not None:
        if is_name(stmt.target, of):
            return "=", string_list(stmt.value, of)
        if item_of(stmt.target, of):
            return "other", None
    if isinstance(stmt, ast.AugAssign):
        if isinstance(stmt.op, ast.Add) and is_name(stmt.target, of):
            return "+=", string_list(stmt.value, of)
        if is_name(stmt.target, of) or item_of(stmt.target, of):
            return "other", None
    if isinstance(stmt, ast.Delete) and any(is_name(t, of) or item_of(t, of) for t in stmt.targets):
        return "other", None
    if isinstance(stmt, ast.ImportFrom) and any((a.asname or a.name) == of for a in stmt.names):
        return "other", None
    if isinstance(stmt, ast.Expr):
        return method_change(stmt.value, of)
    return None

def imported_by_name(call, parameters):
    # What a call imports by the name it is given, read as a call of a function with these parameters: the module, where the name is a text
    # written out and the call writes all that Python reads it from; the module and the names of a `fromlist` that is a list or a tuple of
    # names; False where it writes the name and not the rest (a relative name whose package is no text, a `level` that is not `0`, a
    # `fromlist` that is no such list, a `*` among what it is given); None where the name is no text, or no module's name. A name that is
    # computed is not said by the source (ADR-026 clause 7).
    def text(node):
        whole = isinstance(node, ast.Constant) and isinstance(node.value, str) and not any(c == "\ufffd" or "\ud800" <= c <= "\udfff" for c in node.value)
        return node.value if whole else None

    def is_module(name):
        return bool(name) and all(part.isidentifier() for part in name.split("."))

    named = {keyword.arg: keyword.value for keyword in call.keywords if keyword.arg}

    def given(at):
        return call.args[at] if at < len(call.args) else named.get(parameters[at]) if at < len(parameters) else None

    first = given(0)
    name = text(first) if first is not None else None
    if name is None:
        return None
    spread = any(isinstance(arg, ast.Starred) for arg in call.args) or any(keyword.arg is None for keyword in call.keywords)
    known = all(keyword.arg in parameters and parameters.index(keyword.arg) >= len(call.args) for keyword in call.keywords if keyword.arg)
    written = not spread and known and len(call.args) <= len(parameters)
    level = len(name) - len(name.lstrip("."))
    if len(parameters) > 2:
        # `__import__`: a `level` moves the name under the caller's package, whatever the name is; and a `fromlist` that is a list or a
        # tuple of names is what is taken of the module, as `from module import name` takes it, a module of it among it.
        at = given(4)
        if not (at is None or isinstance(at, ast.Constant) and type(at.value) is int and at.value == 0):
            return False
        if not is_module(name):
            return None
        if not written:
            return False
        taken = given(3)
        if taken is None or isinstance(taken, ast.Constant) and taken.value is None:
            return name
        # A name with no dot is the module that the call returns, whatever the list holds: what is taken of it is not written.
        unwritten = False if "." in name else {"module": name, "names": None}
        if not isinstance(taken, (ast.List, ast.Tuple)):
            return unwritten
        names = [text(item) for item in taken.elts]
        if any(each is None or not each.isidentifier() for each in names):
            return unwritten
        return {"module": name, "names": names} if names else name
    if not level:
        return (name if written else False) if is_module(name) else None
    rest = name[level:]
    if rest and not is_module(rest):
        return None
    package = text(given(1)) if written and given(1) is not None else None
    bits = package.rsplit(".", level - 1) if package else []
    if len(bits) < level or not is_module(bits[0]):
        return False
    return f"{bits[0]}.{rest}" if rest else bits[0]

class Facts:
    def __init__(self):
        self.imports, self.defs, self.calls, self.references, self.all = [], [], [], [], []
        # The reads under `if TYPE_CHECKING:`, which never run (bug 0979).
        self.typing_reads = []
        self.variables, self.handlers, self.type_aliases, self.lazy_modules, self.pytest_plugins = [], [], [], [], []
        # The classes around the statement, innermost last: each one's qualname and symbol table.
        self.classes = []
        # The kinds of the scopes around the statement, innermost last.
        self.kinds = []
        # The scopes of the code around, innermost last: each one's table and its node.
        self.tables = [(TOP, tree)]
        self.used_tables = set()
        # The list, set and dict comprehensions around, innermost last: the number of scopes
        # around each and the names it binds.
        self.comprehensions = []
        # The names of the classes around, innermost last, whose private names are mangled.
        self.private = []
        # The qualnames of the definitions around, innermost last, and whether each is a function.
        self.qualnames = []
        # The type parameters of the generic definitions and aliases around, innermost last.
        self.type_params = []
        # The class each scope in `tables` is in, for its private names.
        self.table_private = [None]
        # The code each scope in `tables` is compiled to (its candidates), and each import's index
        # in the facts by its alias.
        self.codes = [[CODE]]
        self.alias_index = {}
        self.def_index = {}
        self.type_checking = self.import_error = self.function = self.tries = 0
        self.scope = []

    def context(self):
        return {
            "type_checking": self.type_checking > 0,
            "try_import_error": self.import_error > 0,
            "function": self.function > 0,
        }

    def eager(self, stmt, alias):
        # Whether an import is made at once even of a module `__lazy_modules__` lists: the compiled code's own
        # answer on 3.15, where it has one, else as PEP 810 says it: in a function, a class, under a handler or a `finally`, and a `*`.
        compiled = EAGER.get((stmt.lineno, stmt.col_offset, alias.name if isinstance(stmt, ast.Import) else None))
        return compiled if compiled is not None else bool(self.kinds) or self.tries > 0 or alias.name == "*"

    def qualname(self, stmt):
        first = min([d.lineno for d in stmt.decorator_list] + [stmt.lineno])
        found = QUALNAMES.get((stmt.name, first))
        if found is not None:
            return found
        # A definition in code the compiler removed (after a `return`, under `if False:`) has no
        # code: its qualname is PEP 3155's, from where it is written.
        if not self.qualnames:
            return stmt.name
        parent, kind = self.qualnames[-1]
        return f"{parent}.<locals>.{stmt.name}" if kind == "function" else f"{parent}.{stmt.name}"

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
                made_by = stmt.value.func if isinstance(stmt.value, ast.Call) and dotted_parts(stmt.value.func) and taken_of_a_call(stmt.value.func) is None and target is targets[0] and len(targets) == 1 and target is name else None
                field = bool(self.classes) and not self.classes[-1][1].lookup(self.mangled(name.id)).is_declared_global()
                self.variables.append({
                    "line": name.lineno, "col": name.col_offset, "name": name.id,
                    "qualname": f"{self.classes[-1][0]}.{name.id}" if field else name.id,
                    "annotation": annotation, "has_value": value, "in_class": field,
                    "class": self.classes[-1][2] if field else None, "made_by": decorator_name(made_by) if made_by else None,
                    # Whether its scope annotates it is the symbol table's own answer.
                    "annotated": (self.classes[-1][1].lookup(self.mangled(name.id)) if field else TOP.lookup(name.id)).is_annotated(),
                    "first": (self.classes[-1][2] if field else None, name.id) not in {(each["class"], each["name"]) for each in self.variables}
                })

    def handlers_of(self, stmt):
        for handler in stmt.handlers:
            self.handlers.append({
                "line": handler.lineno, "col": handler.col_offset,
                "type": segment(handler.type) if handler.type is not None else None,
                "name": handler.name, "star": not isinstance(stmt, ast.Try),
                "catches": [] if handler.type is None else [
                    decorator_name(t) if dotted_parts(t) else None for t in (handler.type.elts if isinstance(handler.type, ast.Tuple) else [handler.type])
                ],
                "body": body_shape(handler.body), "within": self.qualnames[-1][0] if self.qualnames else None, **effects(handler.body, handler.name),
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
            for of, changes in (("__all__", self.all), ("__lazy_modules__", self.lazy_modules), ("pytest_plugins", self.pytest_plugins)):
                change = list_change(stmt, of)
                if change is not None:
                    changes.append({"line": stmt.lineno, "op": change[0], "names": change[1]})
        if isinstance(stmt, ast.Import):
            for alias in stmt.names:
                self.alias_index[id(alias)] = len(self.imports)
                self.imports.append({
                    "line": alias.lineno, "kind": "import", "module": alias.name, "level": 0,
                    "name": None, "asname": alias.asname,
                    "lazy": bool(getattr(stmt, "is_lazy", False)), "eager": self.eager(stmt, alias), **self.context(),
                })
        elif isinstance(stmt, ast.ImportFrom):
            for alias in stmt.names:
                self.alias_index[id(alias)] = len(self.imports)
                self.imports.append({
                    "line": alias.lineno, "kind": "from", "module": stmt.module, "level": stmt.level,
                    "name": alias.name, "asname": alias.asname,
                    "lazy": bool(getattr(stmt, "is_lazy", False)), "eager": self.eager(stmt, alias), **self.context(),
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
            self.tries += 1
            self.body(stmt.body)
            for handler in stmt.handlers:
                self.node(handler)
            self.import_error -= 1
            self.tries -= not stmt.finalbody
            self.body(stmt.orelse)
            self.body(stmt.finalbody)
            self.tries -= bool(stmt.finalbody)
        elif isinstance(stmt, (ast.Try, getattr(ast, "TryStar", ast.Try))):
            self.tries += 1
            self.body(stmt.body)
            for handler in stmt.handlers:
                self.node(handler)
            self.tries -= not stmt.finalbody
            self.body(stmt.orelse)
            self.body(stmt.finalbody)
            self.tries -= bool(stmt.finalbody)
        elif isinstance(stmt, ast.TypeAlias):
            self.type_params.append({t.name for t in stmt.type_params})
            self.children(stmt)
            self.type_params.pop()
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
            **self.resolution(parts, first_name(node), (node.lineno, node.col_offset)),
        })
        if self.type_checking:
            self.typing_reads.append((node.lineno, node.col_offset))

    def called_as_a_decorator(self, node):
        # One that is a name alone is called with what it decorates: a `CALL` at the name, in the compiled code.
        parts = dotted_parts(node)
        if parts:
            self.calls.append({
                "line": node.lineno, "col": node.col_offset, "callee": segment(node), "parts": parts, "text": None, "decorator": True, "arguments": [],
                **self.resolution(parts, first_name(node), (node.lineno, node.col_offset)),
            })

    def resolution(self, parts, first, place):
        # What the dotted name `parts`, whose first name is the node `first`, names (task 19), by
        # CPython's lookup of that name (spike 0693).
        scope = "/".join(table.get_name() for table, _ in self.tables)
        out = {"scope": scope, "lookup": None, "bound": None, "qualified": None, "declined": None, "imports": []}
        if parts and isinstance(first, ast.Call):
            # What is taken of a call: a name of its own that is given what the call returns and nothing else. No scope binds it,
            # so it is read as a function's own is.
            return {**out, "lookup": "fast", "bound": "local", "opaque": True, "value": True, "held": [("within", first)], "held_alone": True}
        if not parts or not isinstance(first, ast.Name):
            return out
        table = self.tables[-1][0]
        symbol = lookup(table, self.mangled(first.id))
        local_here = any(depth == len(self.tables) and first.id in names for depth, names in self.comprehensions) or (
            table_kind(table) == "function" and symbol is not None and symbol.is_local())
        kind, code = lookup_of(first, self.codes[-1], local_here)
        # `__debug__` is a constant CPython compiles in: never looked up, and not removed code.
        if kind is None and first.id != "__debug__" and removed(first):
            REMOVED.append(list(place))
        # Compiled in a scope of the compiler's own inside the one it is written in.
        hidden = code is not None and all(code is not own for own in self.codes[-1])
        out["lookup"] = kind
        binder, fallback = self.binder(parts[0], kind, hidden, first)
        # Once a statement directly in a class's body has bound the name, it is the class's and nothing around it is read.
        out["in_its_class"] = binder is not None and settled(binder, self.mangled(parts[0]), place)
        if out["in_its_class"]:
            fallback = None
        out["own_defs"] = [stmt for scope in (binder, fallback) if scope is not None and scope[0] is not TOP
                           for stmt in self.defined(self.mangled(parts[0]), scope, place)]
        origin, aliases = self.bound_by(parts[0], binder)
        if origin == ("local",) and fallback is not None:
            # A class's name bound otherwise than by an import is read from the scope it falls
            # back to until the class binds it: whatever that scope's answer is but a local
            # (spike 0693, decision 3).
            fallen, fallen_aliases = self.bound_by(parts[0], fallback)
            if fallen != ("local",):
                origin, aliases = fallen, fallen_aliases
        out["imports"] = aliases
        values = [value for scope in (binder, fallback) if scope is not None for value in self.assigned(parts[0], scope)]
        # A parameter's value is whatever a caller gives.
        parameter = any(symbol is not None and symbol.is_parameter() for scope in (binder, fallback) if scope is not None
                        for symbol in [lookup(scope[0], self.mangled(parts[0]))])
        held = [value[1] for value in values if isinstance(value, tuple)]
        out["aliases"], out["opaque"] = [value for value in values if isinstance(value, ast.AST)], OTHER in values or bool(held)
        out["value"] = parameter or OTHER in values or VALUE in values or bool(held)
        # The calls of a dotted name whose value it is given, and whether nothing else gives it what no name says.
        out["held"], out["held_alone"] = held, bool(held) and not (parameter or OTHER in values or VALUE in values)
        if origin[0] == "import":
            out["bound"], out["qualified"] = "import", ".".join([origin[1]] + parts[1:])
        elif origin[0] == "unbound":
            out["bound"], out["qualified"] = "none", ".".join(parts)
        elif origin == ("declined", "star-import"):
            out["bound"], out["declined"] = "none", origin[1]
        elif origin[0] == "declined":
            out["bound"], out["declined"] = "import", origin[1]
        else:
            out["bound"] = "local"
        return out

    def mangled(self, name):
        # `name` as the table holds it: in a class, and in the scopes in it, `__x` is `_C__x`.
        if not self.private or len(name) < 3 or not name.startswith("__") or name.endswith("__") or "." in name:
            return name
        stripped = self.private[-1].lstrip("_")
        return f"_{stripped}{name}" if stripped else name

    def free_binder(self, name, include_here=False):
        # The nearest scope around the current one that binds `name` for a closure, a
        # comprehension's among them; a class's names are not seen. With `include_here`, the lookup
        # is compiled in a scope of the compiler's own inside the current one, which is searched
        # too. `None` for one of the compiler's own (a type parameter's scope).
        start = len(self.tables) - 1 if include_here else len(self.tables) - 2
        for index in range(start, -1, -1):
            for frame_depth, names in reversed(self.comprehensions):
                if frame_depth == index + 1 and name in names:
                    return None
            table, node = self.tables[index]
            symbol = lookup(table, self.mangled(name))
            if table_kind(table) == "function" and symbol is not None and symbol.is_local():
                return (table, node)
        return None

    def binder(self, name, kind, hidden, first):
        # The scope whose binding CPython's lookup `kind` reads: a table and its node, or `None`
        # for a comprehension's or one of the compiler's own scopes; and for a class's names, the
        # scope it falls back to.
        here = self.tables[-1]
        here_binds = binds_in(here[0], self.mangled(name))
        class_binds = table_kind(here[0]) == "class" and here_binds
        if kind in ("fast", "cell"):
            if hidden or any(depth == len(self.tables) and name in names for depth, names in self.comprehensions):
                return None, None
            return (here if here_binds else None), None
        if kind == "free":
            return self.free_binder(name, hidden), None
        if kind == "class_or_free":
            free = self.free_binder(name, hidden)
            return (here, free) if class_binds else (free, None)
        if kind in ("name", "class_or_global") and here_binds and here is not self.tables[0]:
            return here, self.tables[0]
        if kind is None:
            # Never compiled. In code the compiler removed, by the comprehensions and type
            # parameters around it, as the code would read it; then, as an annotation's, by the
            # table of the scope it is written in.
            removed_code = (first.lineno, first.col_offset) not in ANNOTATION_SPANS
            if removed_code and (any(name in names for _, names in self.comprehensions) or any(name in frame for frame in self.type_params)):
                return None, None
            symbol = lookup(here[0], self.mangled(name))
            if symbol is not None and symbol.is_free():
                return self.free_binder(name), None
            if symbol is not None and symbol.is_local():
                return here, None
        return self.tables[0], None

    def bound_by(self, name, binder):
        # What `name` is as `binder` binds it, and the aliases of the imports that bind it.
        if binder is None:
            return ("local",), []
        table, node = binder
        private = next((p for (t, _), p in zip(self.tables, self.table_private) if t is table), None)
        wanted = self.mangled(name)
        imported = []
        if isinstance(getattr(node, "body", None), list):
            imported = import_origins(node.body, wanted, private, global_too=table is TOP)
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            imported += nonlocal_import_origins(node, wanted)
        if table is TOP:
            imported += global_import_origins(name)
        aliases = [alias for _, alias in imported]
        if imported:
            # Read as the import, whatever else binds it (spike 0693).
            return origin_of(imported), aliases
        if binds_in(table, wanted):
            return ("local",), []
        return (("declined", "star-import") if STAR else ("unbound",)), []

    def assigned(self, name, binder):
        # What assignments give `name` as `binder` binds it.
        table, node = binder
        private = next((p for (t, _), p in zip(self.tables, self.table_private) if t is table), None)
        wanted = self.mangled(name)
        values = assigned_in(node, wanted, private, global_too=table is TOP)
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            values += assigned_elsewhere(node, wanted, ast.Nonlocal)
        return values + (assigned_elsewhere(tree, name, ast.Global) if table is TOP else [])

    def defined(self, wanted, binder, place):
        # The classes and the functions that a class's body or a function gives the name `wanted`: of a class's, whose names are
        # read as its statements run, those that have ended at `place`.
        table, node = binder
        private = next((p for (t, _), p in zip(self.tables, self.table_private) if t is table), None)
        bodies = [(node, private)]
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            bodies += [(inner, None) for inner in scope_bodies(node) if not isinstance(inner, ast.ClassDef)
                       and any(isinstance(stmt, ast.Nonlocal) and wanted in stmt.names for stmt in statements(inner.body))]
        found = []
        for body, private in bodies:
            held = list(statements(body.body)) if isinstance(getattr(body, "body", None), list) else []
            elsewhere = {mangle(name, private) for stmt in held if isinstance(stmt, (ast.Global, ast.Nonlocal)) for name in stmt.names}
            if body is node and wanted in elsewhere:
                continue
            found += [stmt for stmt in held if isinstance(stmt, DEFINITIONS) and mangle(stmt.name, private) == wanted
                      and (not isinstance(node, ast.ClassDef) or has_ended(stmt, place))]
        return found

    def enter(self, name, line, node, walk):
        table = find_table(self.tables[-1][0], name, line, self.used_tables)
        if table is None:
            # A lambda or a comprehension in an annotation no table holds (under
            # `from __future__ import annotations`): no scope.
            walk()
            return
        self.tables.append((table, node))
        self.table_private.append(self.private[-1] if self.private else None)
        # The code it compiles to: a definition's starts at its first decorator.
        first = min([d.lineno for d in getattr(node, "decorator_list", [])] + [line])
        code_name = name if name.startswith("<") or isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)) else f"<{name}>"
        self.codes.append(CODES_BY_NAME.get((code_name, first), []))
        walk()
        self.codes.pop()
        self.table_private.pop()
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
        self.def_index[id(stmt)] = len(self.defs)
        self.defs.append({
            "line": stmt.lineno, "name": stmt.name, "qualname": self.qualname(stmt),
            "in_class": IN_CLASS[(stmt.name, stmt.lineno)], "decorators": [segment(d) for d in stmt.decorator_list],
            "decorator_names": [decorator_name(d) for d in stmt.decorator_list],
            "first_line": stmt.decorator_list[0].lineno if stmt.decorator_list else stmt.lineno,
            "type_params": type_params(getattr(stmt, "type_params", [])), "kind": "function", "async": isinstance(stmt, ast.AsyncFunctionDef),
            "params": self.params(stmt.args),
            "returns": segment(stmt.returns) if stmt.returns is not None else None,
        })
        # In the order the table is built, by which two lambdas on one line are told apart.
        args = stmt.args
        for default in [*args.defaults, *filter(None, args.kw_defaults)]:
            self.node(default)
        for decorator in stmt.decorator_list:
            # Before what the decorator holds: of the calls that start at one place, the call that Python makes of it is the one
            # around, which is the first (`@__import__("functools").cache`).
            self.called_as_a_decorator(decorator)
            self.node(decorator)
        self.type_params.append({t.name for t in getattr(stmt, "type_params", [])})
        for type_param in getattr(stmt, "type_params", []):
            self.node(type_param)
        for arg in [*args.posonlyargs, *args.args, *filter(None, [args.vararg, args.kwarg]), *args.kwonlyargs]:
            if arg.annotation is not None:
                self.node(arg.annotation)
        if stmt.returns is not None:
            self.node(stmt.returns)
        self.scope.append(stmt.name)
        self.kinds.append("function")
        self.function += 1
        self.qualnames.append((self.qualname(stmt), "function"))
        self.enter(stmt.name, stmt.lineno, stmt, lambda: self.body(stmt.body))
        self.qualnames.pop()
        self.type_params.pop()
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
        at = len(self.defs)
        self.def_index[id(stmt)] = len(self.defs)
        self.defs.append({
            "line": stmt.lineno, "name": stmt.name, "qualname": self.qualname(stmt),
            "in_class": IN_CLASS[(stmt.name, stmt.lineno)], "decorators": [segment(d) for d in stmt.decorator_list],
            "decorator_names": [decorator_name(d) for d in stmt.decorator_list],
            "first_line": stmt.decorator_list[0].lineno if stmt.decorator_list else stmt.lineno,
            "type_params": type_params(getattr(stmt, "type_params", [])), "kind": "class", "bases": [text for _, text in items],
            "base_names": [base_name(base) for base in stmt.bases],
        })
        for decorator in stmt.decorator_list:
            # Before what the decorator holds: of the calls that start at one place, the call that Python makes of it is the one
            # around, which is the first (`@__import__("functools").cache`).
            self.called_as_a_decorator(decorator)
            self.node(decorator)
        self.type_params.append({t.name for t in getattr(stmt, "type_params", [])})
        for type_param in getattr(stmt, "type_params", []):
            self.node(type_param)
        for base in stmt.bases:
            self.node(base)
        for keyword in stmt.keywords:
            self.node(keyword)
        self.scope.append(stmt.name)
        self.classes.append((self.qualname(stmt), CLASS_TABLES[(stmt.name, stmt.lineno)], at))
        self.kinds.append("class")
        self.private.append(stmt.name)
        self.qualnames.append((self.qualname(stmt), "class"))
        self.enter(stmt.name, stmt.lineno, stmt, lambda: self.body(stmt.body))
        self.qualnames.pop()
        self.type_params.pop()
        self.private.pop()
        self.kinds.pop()
        self.classes.pop()
        self.scope.pop()

    def node(self, node):
        if isinstance(node, ast.stmt):
            self.stmt(node)
            return
        if isinstance(node, ast.Call):
            parts = dotted_parts(node.func)
            # What it imports where it is `__import__`, and where it is `importlib.import_module`, as far as it writes that.
            by_name = {key: said for key, said in (("as_import", imported_by_name(node, ("name", "globals", "locals", "fromlist", "level"))),
                                                   ("as_import_module", imported_by_name(node, ("name", "package")))) if said is not None}
            self.calls.append({
                "line": node.lineno, "col": node.col_offset, "callee": segment(node.func), "parts": parts,
                "text": node.args[0].value if len(node.args) == 1 and not node.keywords and isinstance(node.args[0], ast.Constant)
                and isinstance(node.args[0].value, str) and not any(c == "\ufffd" or "\ud800" <= c <= "\udfff" for c in node.args[0].value) else None,
                "arguments": arguments(node), **by_name,
                **self.resolution(parts, first_name(node.func), (node.lineno, node.col_offset)),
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
        if isinstance(node, (ast.ListComp, ast.SetComp, ast.DictComp)):
            # Its first iterable is read outside it. Inlined (PEP 709), the names its targets bind
            # are its own throughout it; in a scope that sees a class's names it is a scope of its
            # own, which the table has.
            self.node(node.generators[0].iter)
            def inside():
                for at, clause in enumerate(node.generators):
                    self.node(clause.target)
                    if at > 0:
                        self.node(clause.iter)
                    for condition in clause.ifs:
                        self.node(condition)
                # A dict's value before its key, as the table is built (`function_def`).
                for element in [getattr(node, "value", None), getattr(node, "key", None), getattr(node, "elt", None)]:
                    if element is not None:
                        self.node(element)
            kind = {ast.ListComp: "listcomp", ast.SetComp: "setcomp", ast.DictComp: "dictcomp"}[type(node)]
            name = f"<{kind}>" if LATE_NAMES else kind
            if find_table(self.tables[-1][0], name, node.lineno, set()) is not None:
                self.enter(name, node.lineno, node, inside)
                return
            names = {name.id for clause in node.generators for name in bound_names(clause.target)}
            self.comprehensions.append((len(self.tables), names))
            inside()
            self.comprehensions.pop()
            return
        if loaded_name(node):
            # A dotted name holds nothing else to read; but what is taken of a call holds the call.
            self.reference(node)
            if taken_of_a_call(node) is not None:
                self.node(taken_of_a_call(node))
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
# The comments of other type checkers, which CPython knows nothing of, in any part of a comment; and a `type: ignore` that
# does not begin it, which pyright reads. `ignore` ends where CPython ends it.
OTHERS = re.compile(r"#[ \t]*(?:pyright|ty|pyrefly):[ \t]*ignore(?![A-Za-z0-9-]|[^\x00-\x7f])|#.*#[ \t]*type:[ \t]*ignore(?![A-Za-z0-9]|[^\x00-\x7f])")
comments = []
# `newline=""` keeps a lone carriage return a line end, as CPython's tokenizer reads the file.
for token in tokenize.generate_tokens(io.StringIO(source, newline="").readline):
    if token.type != tokenize.COMMENT:
        continue
    if TYPE_IGNORES is not None and token.start[0] in TYPE_IGNORES and token.start[0] not in UNKNOWN_TYPE_COMMENTS:
        kind = "type_ignore"
    elif OTHERS.search(token.string):
        kind = "type_ignore"
    elif "eess-exclude" in token.string:
        kind = "eess_exclude"
    else:
        continue
    comments.append({"line": token.start[0], "kind": kind, "text": token.string})
# Each resolution's imports by their index in the facts.
# Of two that start at one place (`__import__("os").system` and its `__import__`), the one around, which is the first.
PLACES = {}
for at, reference in enumerate(facts.references):
    PLACES.setdefault((reference["line"], reference["col"]), at)
# Each call by its index: of two that start at one place (`f()()`), the one around, which is the first.
CALLED, WITHIN = {}, {}
for at, call in enumerate(facts.calls):
    CALLED.setdefault((call["line"], call["col"]), at)
    WITHIN[call["line"], call["col"]] = at
for fact in facts.calls + facts.references:
    fact["imports"] = sorted(facts.alias_index[id(alias)] for alias in fact["imports"])
    # Left out where there is none, as eess-py-native writes them.
    fact["aliases"] = sorted({PLACES[value.lineno, value.col_offset] for value in fact.get("aliases", [])})
    # The call that something is taken of in its own expression is, of those that start at its place, the one within: the last.
    fact["held"] = sorted({WITHIN[value[1].lineno, value[1].col_offset] if isinstance(value, tuple) else CALLED[value.lineno, value.col_offset]
                           for value in fact.get("held", [])})
    fact["own_defs"] = sorted({facts.def_index[id(stmt)] for stmt in fact.get("own_defs", [])})
    for field in ("aliases", "opaque", "value", "held", "held_alone", "own_defs", "in_its_class"):
        if not fact.get(field):
            fact.pop(field, None)
# The module's own names that an assignment gives another's value: what is bound at its top, or under `global`.
assigned_in(tree, "", None)
names = {name for name, _ in ASSIGNED[id(tree)][0]} | {name for scope in scope_bodies(tree) for stmt in statements(scope.body)
                                                        if isinstance(stmt, ast.Global) for name in stmt.names}
MODULE_ALIASES = [{"name": name, "reference": at} for name in sorted(names)
                  for at in sorted({PLACES[value.lineno, value.col_offset] for value in
                                    assigned_in(tree, name, None) + assigned_elsewhere(tree, name, ast.Global) if isinstance(value, ast.AST)})]
# And those that one gives a value no one name says.
GIVEN = {name: assigned_in(tree, name, None) + assigned_elsewhere(tree, name, ast.Global) for name in names}
VALUES = sorted(name for name in names if any(isinstance(value, (str, tuple)) for value in GIVEN[name]))
# And those that are given what a call of a dotted name gives.
MODULE_HELD = [{"name": name, "call": at} for name in sorted(names)
               for at in sorted({CALLED[value[1].lineno, value[1].col_offset] for value in GIVEN[name] if isinstance(value, tuple)})]
IMPORTED = sorted(({"name": name, "import": at} for name in names | {name for name in (each["asname"] or (each["name"] or each["module"].partition(".")[0])
                                                                                      for each in facts.imports) if name != "*"}
                   for at in {facts.alias_index[id(alias)] for _, alias in import_origins(tree.body, name, None, global_too=True) + global_import_origins(name)}),
                  key=lambda given: (given["name"], given["import"]))


answer = {
    "imports": facts.imports, "defs": facts.defs, "type_aliases": facts.type_aliases,
    "variables": facts.variables, "calls": facts.calls,
    "references": facts.references, "handlers": facts.handlers, "all": facts.all,
    "lazy_modules": facts.lazy_modules, "aliases": MODULE_ALIASES, "imported": IMPORTED, "values": VALUES, "scopes": SCOPES,
    "comments": comments,
}
if MODULE_HELD:
    answer["held"] = MODULE_HELD
if facts.pytest_plugins:
    answer["pytest_plugins"] = facts.pytest_plugins
if REMOVED:
    # Names in code the compiler removed: no lookup to compare (tests/facts_cases.rs).
    answer["removed"] = sorted(set(map(tuple, REMOVED)))
if UNKNOWN_TYPE_COMMENTS or TYPE_IGNORES is None:
    # The lines whose comment CPython's parser could not read as a type comment; `true`: none read.
    answer["type_ignores_unknown"] = sorted(UNKNOWN_TYPE_COMMENTS) if TYPE_IGNORES is not None else True
if facts.typing_reads:
    # The reads of names that never run, each by its index: for the rules' evaluator, and no field of the facts.
    answer["typing_reads"] = sorted(PLACES[at] for at in facts.typing_reads)
if facts.imports:
    # Where what each import gives has been imported for certain, for the same evaluator: from its place to the end of the block its statement is in,
    # and so in every block and function inside that. Behind the block it may have been skipped: one arm of an `if`, the body of a function. Not
    # so in the `else` of the `try` whose body the block is: that runs only once the body has run to its end.
    blocks = [(block, node.orelse if name == "body" and isinstance(node, (ast.Try, ast.TryStar)) else []) for node in ast.walk(tree)
              for name, block in ast.iter_fields(node) if isinstance(block, list) and block and isinstance(block[-1], ast.stmt)]
    made = {facts.alias_index[id(alias)]: [[[first.lineno, first.col_offset], [last.end_lineno, last.end_col_offset]]
                                           for first, last in ((alias, block[-1]), *((orelse[0], orelse[-1]) for _ in orelse[:1]))]
            for block, orelse in blocks for stmt in block if isinstance(stmt, (ast.Import, ast.ImportFrom)) for alias in stmt.names}
    answer["made"] = [made[index] for index in range(len(facts.imports))]
print(json.dumps(answer))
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
    facts = json.loads(out)
    for unwritten in ("typing_reads", "made"):
        facts.pop(unwritten, None)
    return facts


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
