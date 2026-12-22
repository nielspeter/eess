"""Whether the text that writes a rule leaves it to anything that could judge it (bug 0873). A rule is judged where a
terminal is called, so one that is written and left (`modules(p).should().not_import(x)`, and no `.check()`) judges nothing,
and the test it stands in passes. Python tells of a coroutine never awaited when it lets it go; that comes too late to fail
anything (an exception in `__del__` is ignored), and is said of rules rightly held as well, as the others of a function that
returns several. The text is certain instead: where the statement ends with the rule, or gives it a name the function
never reads, nothing can judge it, whatever runs. A rule handed to anything (a call, a list, a `return`, an attribute, a
module's name) is not told of. Read with Python's own parser, once for each file and state of it; a text that cannot be
read (typed at a prompt, made by `exec`) tells nothing. Standard library only."""

from __future__ import annotations

import ast
import functools
import itertools
import os
import warnings
from types import FrameType

__all__ = ["left"]

#: A call of a method: the method's name, and the line and column the call ends at, which the interpreter gives for each
#: form of it (where it begins, it gives differently for a chain over lines).
Site = tuple[str, int | None, int | None]

#: What reads a function's names without writing them.
READS_ALL = frozenset({"breakpoint", "dir", "eval", "exec", "locals", "vars"})


def left(author: FrameType, step: str) -> bool:
    """Whether the call of `step` that `author` is making leaves its value to nothing."""
    code = author.f_code
    try:
        stat = os.stat(code.co_filename)
        sites = _sites(code.co_filename, stat.st_mtime_ns, stat.st_size)
    except (OSError, SyntaxError, ValueError):
        return False
    # The line first: where the interpreter is on it takes a walk of the code, too long for each step of a large module.
    here = sites.get(author.f_lineno)
    if here is None:
        return False
    _, line, _, column = next(itertools.islice(code.co_positions(), author.f_lasti // 2, None))
    return (step, line, column) in here


@functools.cache
def _sites(file: str, _changed: int, _size: int) -> dict[int, set[Site]]:
    """The calls of a method in `file` whose value nothing takes, by each line one is on."""
    with open(file, "rb") as source, warnings.catch_warnings():
        warnings.simplefilter("ignore")  # what the parser says of the author's text, it has said as it was compiled
        tree = ast.parse(source.read())
    taker = {value: node for node in ast.walk(tree) for value in ast.iter_child_nodes(node)}

    def ends(value: ast.AST) -> bool:
        """Whether a statement ends with `value`: with it alone, or an attribute of it that nothing calls (`rule.check`)."""
        by = taker[value]
        if isinstance(by, ast.Attribute):
            return ends(by)
        return isinstance(by, ast.Expr) or (isinstance(by, ast.Assert) and isinstance(value, ast.Attribute))

    def unread(value: ast.AST) -> bool:
        """Whether `value` is given a name of the function's own, which no statement of it does more than end with. One
        that starts with `_` says so itself."""
        by = taker[value]
        if isinstance(by, ast.Attribute):
            return unread(by)
        target = by.targets[0] if isinstance(by, ast.Assign) and len(by.targets) == 1 else by.target if isinstance(by, ast.AnnAssign) else None
        if not isinstance(target, ast.Name) or target.id.startswith("_"):
            return False
        scope = taker[by]
        while not isinstance(scope, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef, ast.Module)):
            scope = taker[scope]
        if isinstance(scope, (ast.ClassDef, ast.Module)):
            return False
        for node in ast.walk(scope):
            if isinstance(node, (ast.Global, ast.Nonlocal)) and target.id in node.names:
                return False
            if isinstance(node, ast.Name) and isinstance(node.ctx, ast.Load):
                if node.id in READS_ALL or (node.id == target.id and not ends(node)):
                    return False
        return True

    sites: dict[int, set[Site]] = {}
    for node in taker:
        if isinstance(node, ast.Call) and isinstance(node.func, ast.Attribute) and (ends(node) or unread(node)):
            for line in range(node.lineno, (node.end_lineno or node.lineno) + 1):
                sites.setdefault(line, set()).add((node.func.attr, node.end_lineno, node.end_col_offset))
    return sites
