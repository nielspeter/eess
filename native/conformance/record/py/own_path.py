"""Whether a package's `__init__` extends its own `__path__` by one of the two documented namespace forms, by Python's
parse of it: the reference evaluator's reading, asked by `rules.py`.

eess-py judges the source as it is written (ADR-026). `__path__ = pkgutil.extend_path(__path__, __name__)` and
`pkg_resources.declare_namespace(__name__)` say, in the source, that other folders hold modules of the package too.
Anything else a package does with its path, or may do without naming it, is not followed: its submodules are those
its own folder holds. Nothing is run and nothing is matched as text.
"""

import ast
import pathlib
import warnings

READS, ADDS, NOT_READ = "reads", "adds", "not-read"
PATH = "__path__"


def source_of(path: str) -> str:
    """The text of a module that eess-py reads: in UTF-8, whatever name of it a cookie gives (plan 0686, decision 3)."""
    return pathlib.Path(path).read_text(encoding="utf-8-sig")


class Reading:
    """`use`: `adds` where the source holds one of the two namespace forms, `reads` where it holds none, and `not-read`
    where eess-py does not read it (`init` is none) or Python does not parse it: whether it holds one is then not known."""

    def __init__(self, init: str | None, facts=None):
        self.use = NOT_READ
        if init is None:
            return
        try:
            with warnings.catch_warnings():
                warnings.simplefilter("ignore")
                self.tree = ast.parse(source_of(init))
        except (OSError, SyntaxError, ValueError, RecursionError, MemoryError):
            return
        # How CPython resolves each name read, where its facts were taken; else by the module's own imports.
        self.resolved = None if facts is None else {(r["line"], r["col"], tuple(r["parts"])): r for r in facts["references"]}
        self.origins, self.has_star = self.imported()
        self.use = ADDS if any(self.extends(node) or self.declares(node) for node in ast.walk(self.tree)) else READS

    def extends(self, node) -> bool:
        """`__path__ = extend_path(__path__, __name__)`, and nothing else on either side."""
        return isinstance(node, ast.Assign) and [getattr(target, "id", None) for target in node.targets] == [PATH] \
            and self.is_call_of(node.value, "pkgutil.extend_path") and not node.value.keywords \
            and [getattr(arg, "id", None) for arg in node.value.args] == [PATH, "__name__"]

    def declares(self, node) -> bool:
        """`declare_namespace(__name__)`, and nothing else."""
        return self.is_call_of(node, "pkg_resources.declare_namespace") and not node.keywords \
            and [getattr(arg, "id", None) for arg in node.args] == ["__name__"]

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
