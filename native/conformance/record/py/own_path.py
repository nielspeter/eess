"""What a package's `__init__` does with its own `__path__`, by Python's parse of it (plan 0686, the fourth
round over tasks 33 to 37): the reference evaluator's reading, asked by `rules.py`.

Each use is judged from where it stands: the node that holds it. Only the forms listed here only read the path, or
only add folders after the package's own; **any other replaces it**, so a form nobody thought of makes a module
not known, and never found wrongly. Nothing is run and nothing is matched as text.
"""

import ast
import pathlib
import warnings

READS, ADDS, REPLACES = "reads", "adds", "replaces"
# The path under its name, and the same list as the module's own spec holds it (`__spec__`).
PATH, SAME = "__path__", "submodule_search_locations"
NAMESPACES = ("globals", "locals", "vars")


def source_of(path: str) -> str:
    """The text of a module that eess-py reads: in UTF-8, whatever name of it a cookie gives (plan 0686, decision 3)."""
    return pathlib.Path(path).read_text(encoding="utf-8-sig")


class Reading:
    """`use`: what the uses of the path by its name do; `unseen`: whether something else in the module may change it
    without naming it; `stars`: the modules it takes `*` from, each by its dots and its name. `init` is none where
    eess-py does not read it, and then it may do anything."""

    def __init__(self, init: str | None, facts=None):
        self.use, self.unseen, self.stars = REPLACES, True, []
        if init is None:
            return
        try:
            with warnings.catch_warnings():
                warnings.simplefilter("ignore")
                self.tree = ast.parse(source_of(init))
        except (OSError, SyntaxError, ValueError, RecursionError, MemoryError):
            return
        self.over = {child: node for node in ast.walk(self.tree) for child in ast.iter_child_nodes(node)}
        # How CPython resolves each name read, where its facts were taken; else by the module's own imports.
        self.resolved = None if facts is None else {(r["line"], r["col"], tuple(r["parts"])): r for r in facts["references"]}
        self.origins, self.has_star = self.imported()
        uses = [self.kind(node) for node in ast.walk(self.tree)]
        self.use = REPLACES if REPLACES in uses else ADDS if ADDS in uses else READS
        self.unseen = any(self.reaches(node) for node in ast.walk(self.tree) if self.is_outermost(node))
        self.stars = [(node.level, node.module) for node in ast.walk(self.tree)
                      if isinstance(node, ast.ImportFrom) and any(alias.name == "*" for alias in node.names)]

    # What a name is.

    def imported(self) -> tuple:
        """Each name the module binds anywhere, by where it comes from: an import's origin, or None."""
        origins, star = {}, False
        for node in ast.walk(self.tree):
            if isinstance(node, ast.ImportFrom):
                for alias in node.names:
                    star = star or alias.name == "*"
                    origins.setdefault(alias.asname or alias.name, set()).add(None if node.level else f"{node.module}.{alias.name}")
            elif isinstance(node, ast.Import):
                for alias in node.names:
                    origins.setdefault(alias.asname or alias.name.partition(".")[0], set()).add(alias.name if alias.asname else alias.name.partition(".")[0])
            elif isinstance(node, ast.Name) and not isinstance(node.ctx, ast.Load):
                origins.setdefault(node.id, set()).add(None)
            else:
                for word in (getattr(node, "name", None), getattr(node, "arg", None)):
                    if isinstance(word, str) and not isinstance(node, (ast.alias, ast.keyword)):
                        origins.setdefault(word, set()).add(None)
        return origins, star

    def parts(self, node) -> tuple:
        """A dotted name's names, or none."""
        if isinstance(node, ast.Name):
            return (node.id,)
        inner = self.parts(node.value) if isinstance(node, ast.Attribute) else ()
        return (*inner, node.attr) if inner else ()

    def origin(self, node) -> tuple:
        """What a dotted name names by its import, and whether that is known; one that is not, as it is written."""
        parts = self.parts(node)
        if not parts:
            return None, True
        if self.resolved is not None:
            first = node
            while isinstance(first, ast.Attribute):
                first = first.value
            read = self.resolved.get((first.lineno, first.col_offset, parts))
            if read is not None:
                return (read["qualified"], True) if not read["declined"] else (".".join(parts), False)
        held = self.origins.get(parts[0])
        if held is None:
            return ".".join(parts), not self.has_star
        if held == {None}:
            return None, True
        (one, *others) = held
        return (".".join([one, *parts[1:]]), True) if one and not others else (".".join(parts), not (others and any(held)))

    def is_call_of(self, node, *names: str) -> bool:
        """Whether a node is a call of one of some functions, by what its name is, or of one taken straight from
        `__import__('its module')`."""
        if not isinstance(node, ast.Call):
            return False
        if self.known(node.func) in names:
            return True
        func = node.func
        taken = func.value if isinstance(func, ast.Attribute) and isinstance(func.value, ast.Call) else None
        if taken is None or self.known(taken.func) != "__import__" or len(taken.args) != 1 or not isinstance(taken.args[0], ast.Constant):
            return False
        return f"{taken.args[0].value}.{func.attr}" in names

    def known(self, node) -> str:
        """What a dotted name names, where that is known."""
        name, sure = self.origin(node)
        return (name or "").removeprefix("builtins.") if sure else ""

    def is_outermost(self, node) -> bool:
        return isinstance(node, (ast.Name, ast.Attribute)) and bool(self.parts(node)) and isinstance(node.ctx, ast.Load) \
            and not isinstance(self.over.get(node), ast.Attribute)

    # The uses by name.

    def kind(self, node):
        """What one node does with the path, or None for one that does not name it."""
        if isinstance(node, (ast.Global, ast.Nonlocal)):
            return None
        if isinstance(node, ast.Constant):
            holds = isinstance(node.value, str) and PATH in node.value or isinstance(node.value, bytes) and PATH.encode() in node.value
            # A string that is a statement of its own, as a docstring, does nothing.
            return None if not holds else READS if isinstance(self.over.get(node), ast.Expr) and isinstance(node.value, str) else REPLACES
        if isinstance(node, (ast.Name, ast.Attribute)):
            word = node.id if isinstance(node, ast.Name) else node.attr
            if word == "declare_namespace":
                return self.declares(node)
            if word == SAME and isinstance(node, ast.Attribute):
                return REPLACES if "__spec__" in (getattr(node.value, "id", None), getattr(node.value, "attr", None)) else None
            return self.of_the_path(node) if word == PATH else None
        # Any other node that writes the name itself: an import's, a parameter, a pattern, a definition.
        words = [each for _, value in ast.iter_fields(node) for each in (value if isinstance(value, list) else [value]) if isinstance(each, str)]
        return REPLACES if PATH in words else None

    def declares(self, node) -> str:
        call = self.over.get(node)
        return ADDS if isinstance(call, ast.Call) and call.func is node and self.is_call_of(call, "pkg_resources.declare_namespace") \
            and [getattr(arg, "id", None) for arg in call.args] == ["__name__"] and not call.keywords else REPLACES

    def of_the_path(self, node) -> str:
        holds, own = self.over[node], isinstance(node, ast.Name)
        around = self.over.get(holds)
        if isinstance(holds, ast.Subscript) and holds.value is node:
            return READS if isinstance(holds.ctx, ast.Load) and not isinstance(holds.slice, ast.Slice) else REPLACES
        if isinstance(holds, (ast.For, ast.AsyncFor, ast.comprehension)):
            return READS if holds.iter is node else REPLACES
        if self.is_call_of(holds, "pkgutil.iter_modules", "pkgutil.walk_packages"):
            return READS if holds.args and holds.args[0] is node else REPLACES
        if isinstance(holds, ast.keyword):
            return READS if holds.arg == "path" and self.is_call_of(around, "pkgutil.iter_modules", "pkgutil.walk_packages") else REPLACES
        if not own:
            return REPLACES
        if isinstance(holds, ast.AnnAssign):
            return READS if holds.target is node and holds.value is None else REPLACES
        if isinstance(holds, ast.Attribute):
            return ADDS if holds.attr in ("append", "extend") and isinstance(around, ast.Call) and around.func is holds else REPLACES
        if isinstance(holds, ast.AugAssign):
            return ADDS if holds.target is node and isinstance(holds.op, ast.Add) else REPLACES
        assign = holds if isinstance(holds, ast.Assign) else around
        extends = isinstance(assign, ast.Assign) and [getattr(target, "id", None) for target in assign.targets] == [PATH] \
            and self.is_call_of(assign.value, "pkgutil.extend_path") and not assign.value.keywords \
            and [getattr(arg, "id", None) for arg in assign.value.args] == [PATH, "__name__"]
        return ADDS if extends and (node in assign.targets or node in assign.value.args) else REPLACES

    # What may change it without naming it.

    def reaches(self, node) -> bool:
        """Whether a dotted name that is read may lead to the module's names, or to the module, in a way that does not
        say which of them it changes."""
        name, sure = self.origin(node)
        name, holds = (name or "").removeprefix("builtins."), self.over.get(node)
        if name not in ("exec", "eval") and self.in_getattr(node):
            return False
        called = holds if isinstance(holds, ast.Call) and holds.func is node else None
        if not sure and name.rpartition(".")[2] in ("exec", "eval", *NAMESPACES):
            name = name.rpartition(".")[2]
        if name in ("exec", "eval"):
            return True
        if name in NAMESPACES:
            # With an argument `vars` is another object's; in a function, its own names are.
            if called is not None and name != "globals" and (called.args or self.function_of(node)):
                return False
            return called is None or not self.says_which(called)
        if name == "sys.modules":
            return not (self.is_asked(node) or isinstance(holds, ast.Subscript) and holds.value is node and isinstance(holds.ctx, ast.Load)
                        and (self.is_text(holds.slice) or self.is_plain_attribute(holds)))
        if name.startswith("sys.modules."):
            return not (name == "sys.modules.get" and called is not None and called.args and self.is_text(called.args[0]))
        if name == "__spec__":
            return True
        return name in ("importlib.import_module", "importlib.util.find_spec", "__import__") and called is not None \
            and any(isinstance(arg, ast.Name) and arg.id == "__name__" for arg in called.args[:1])

    def says_which(self, names) -> bool:
        """Whether what is done with a namespace says which name it is for, by its text."""
        holds = self.over.get(names)
        around = self.over.get(holds)
        if self.is_asked(names):
            return True
        if isinstance(holds, ast.Attribute):
            return holds.attr == "get" and isinstance(around, ast.Call) and around.func is holds and bool(around.args) and self.is_text(around.args[0])
        if not isinstance(holds, ast.Subscript) or holds.value is not names:
            return False
        return self.is_text(holds.slice)

    def in_getattr(self, node) -> bool:
        """Whether a node is in the module's own `__getattr__`, which Python calls once the module has run, for a name
        it does not have, and a package always has its path. What it sets by names it computes is not read."""
        while (function := self.function_of(node)) is not None:
            if getattr(function, "name", None) == "__getattr__" and self.over.get(function) is self.tree:
                return True
            node = self.over.get(function)
        return False

    def function_of(self, node):
        """The function whose body holds a node: a decorator, a default and an annotation are of the scope around."""
        while node is not None:
            inner, node = node, self.over.get(node)
            if isinstance(node, ast.Lambda) or isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)) and inner in node.body:
                return node
        return None

    def is_asked(self, node) -> bool:
        """`… in node`, which changes nothing."""
        holds = self.over.get(node)
        return isinstance(holds, ast.Compare) and node in holds.comparators and all(isinstance(op, (ast.In, ast.NotIn)) for op in holds.ops)

    def is_plain_attribute(self, node) -> bool:
        holds = self.over.get(node)
        return isinstance(holds, ast.Attribute) and isinstance(holds.ctx, ast.Load) and not holds.attr.startswith("__")

    @staticmethod
    def is_text(node) -> bool:
        return isinstance(node, ast.Constant) and isinstance(node.value, str)


def listed(path: str) -> tuple:
    """What a module's `__all__` is put together from: its texts, and the names of other lists in it (`first_all`,
    `first.__all__`); and whether that is all of it: each time `__all__` is named, it is given a list, a sum of lists,
    or more of one."""
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        tree = ast.parse(source_of(path))
    over = {child: node for node in ast.walk(tree) for child in ast.iter_child_nodes(node)}
    texts, names, read = [], [], True

    def take(node) -> bool:
        if isinstance(node, ast.Constant) and isinstance(node.value, str):
            texts.append(node.value)
            return True
        if isinstance(node, (ast.List, ast.Tuple)):
            return all([take(each) for each in node.elts])
        if isinstance(node, ast.Starred):
            return take(node.value)
        if isinstance(node, ast.BinOp) and isinstance(node.op, ast.Add):
            return all([take(node.left), take(node.right)])
        parts, inner = [], node
        while isinstance(inner, ast.Attribute):
            parts, inner = [inner.attr, *parts], inner.value
        if not isinstance(inner, ast.Name):
            return False
        if parts or inner.id != "__all__":
            names.append((inner.id, *parts))
        return True

    for node in ast.walk(tree):
        if not isinstance(node, ast.Name) or node.id != "__all__":
            continue
        holds, around = over[node], over.get(over[node])
        if isinstance(holds, ast.Assign) and node in holds.targets or isinstance(holds, ast.AnnAssign) and node is holds.target and holds.value \
                or isinstance(holds, ast.AugAssign) and node is holds.target and isinstance(holds.op, ast.Add):
            read = take(holds.value) and read
        elif isinstance(holds, ast.Attribute) and holds.attr in ("extend", "append") and isinstance(around, ast.Call) and around.func is holds \
                and isinstance(over.get(around), ast.Expr) and len(around.args) == 1 and not around.keywords:
            read = take(around.args[0]) and read
        elif not isinstance(node.ctx, ast.Load) and not isinstance(holds, ast.AnnAssign) or isinstance(holds, (ast.Subscript, ast.Attribute)):
            # Changed in another way, or handed a method that may change it.
            read = False
    return texts, names, read
