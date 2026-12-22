"""Whether the text that writes a rule leaves it to anything that could judge it (bug 0873). A rule is judged where a
terminal is called, so one that is written and left (`modules(p).should().not_import(x)`, and no `.check()`) judges nothing,
and the test it stands in passes. Python tells of a coroutine never awaited when it lets it go; that comes too late to fail
anything (an exception in `__del__` is ignored), and is said of rules rightly held as well, as the others of a function that
returns several. The text is certain instead: where the statement ends with the rule, or gives it a name the function
never reads, nothing can judge it, whatever runs. A rule handed to anything (a call, a list, a `return`, an attribute, a
module's name) is not told of, nor is `rule.check` where the rule was made elsewhere: the text is then the same as that of a
program that only asks whether the terminal is there (bug 0872). Read with Python's own parser, once for each file and
state of it; a text that cannot be read (typed at a prompt, made by `exec`) tells nothing. `rules_test(RULES)` asks the same of the
test it makes (bug 0891). Standard library only."""

from __future__ import annotations

import ast
import functools
import itertools
import os
import warnings
from types import FrameType

__all__ = ["left"]

#: A step called: its name, and the line and column it ends at, which the interpreter gives for each form of a call (where it
#: begins, it gives differently for a chain over lines).
Site = tuple[str, int | None, int | None]

TERMINALS = frozenset({"check", "violations", "warn"})

#: The function that is asked of beside the steps, by its own name or as an attribute of its module. No other bare call is listed:
#: none is asked of, and a file that lists nothing costs nothing.
MAKES_A_TEST = "rules_test"

#: What reads a function's names without writing them, itself or as an attribute (`pdb.set_trace`, `frame.f_locals`).
READS_ALL = frozenset({"breakpoint", "dir", "eval", "exec", "f_locals", "locals", "set_trace", "vars"})


def left(author: FrameType, name: str) -> str | None:
    """Whether the call of the step (or of `rules_test`) `name` that `author` is making is left to nothing: `None` where it may not be, and else
    the terminal that is looked up on it and not called (`.check` on line 3), or nothing, where there is none."""
    code = author.f_code
    try:
        stat = os.stat(code.co_filename)
        sites = _sites(code.co_filename, stat.st_mtime_ns, stat.st_size)
    except (OSError, SyntaxError, ValueError):
        return None
    # The line, and then the column, are each a walk of the code from its start: neither is asked of a file that leaves
    # nothing, nor the column on a line that does not, or a long `RULES` would cost the square of its length.
    here = sites.get(author.f_lineno) if sites else None
    if here is None:
        return None
    _, line, _, column = next(itertools.islice(code.co_positions(), author.f_lasti // 2, None))
    return here.get((name, line, column))


@functools.cache
def _sites(file: str, _changed: int, _size: int) -> dict[int, dict[Site, str]]:
    """The calls of a method that `file` leaves to nothing, by each line one is on."""
    with open(file, "rb") as source, warnings.catch_warnings():
        warnings.simplefilter("ignore")  # what the parser says of the author's text, it has said as it was compiled
        tree = ast.parse(source.read())
    taker = {value: node for node in ast.walk(tree) for value in ast.iter_child_nodes(node)}

    def called(value: ast.AST) -> str | None:
        """The step, or `rules_test`, that `value` calls."""
        by = value.func if isinstance(value, ast.Call) else None
        if isinstance(by, ast.Name) and by.id == MAKES_A_TEST:
            return MAKES_A_TEST
        return by.attr if isinstance(by, ast.Attribute) else None

    def looked_up(value: ast.AST) -> ast.AST:
        """The terminal of `value` that is written after it, or `value`, where none is."""
        by = taker[value]
        return by if isinstance(by, ast.Attribute) and by.attr in TERMINALS else value

    def ends(last: ast.AST) -> bool:
        """Whether a statement is `last` alone, or asserts what is true whatever a rule finds: a terminal that is not called, or
        the test `rules_test` makes. (A rule that is asserted raises by itself.)"""
        by = taker[last]
        true = isinstance(last, ast.Attribute) or called(last) == MAKES_A_TEST
        return isinstance(by, ast.Expr) or (isinstance(by, ast.Assert) and by.test is last and true)

    def uses(value: ast.AST) -> list[ast.AST] | None:
        """What a function does with the name of its own it gives `value`; `None` where it gives none, or where something
        else may read the name. One that starts with `_` says so itself."""
        by = taker[value]
        target = by.targets[0] if isinstance(by, ast.Assign) and len(by.targets) == 1 else by.target if isinstance(by, ast.AnnAssign) else None
        if not isinstance(target, ast.Name) or target.id.startswith("_"):
            return None
        scope = taker[by]
        while not isinstance(scope, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef, ast.Module)):
            scope = taker[scope]
        if isinstance(scope, (ast.ClassDef, ast.Module)):
            return None
        found: list[ast.AST] = []
        for node in ast.walk(scope):
            if isinstance(node, (ast.Global, ast.Nonlocal)) and target.id in node.names:
                return None
            if isinstance(node, ast.Attribute) and node.attr in READS_ALL:
                return None
            if isinstance(node, ast.Name) and isinstance(node.ctx, ast.Load):
                if node.id in READS_ALL:
                    return None
                if node.id == target.id:
                    found.append(looked_up(node))
        return found

    sites: dict[int, dict[Site, str]] = {}
    for node in taker:
        name = called(node)
        if name is None or not isinstance(node, ast.Call):
            continue
        last = looked_up(node)
        after = [] if ends(last) else uses(last)
        if after is None or not all(ends(use) for use in after):
            continue
        uncalled = next((f"`.{end.attr}` on line {end.end_lineno}" for end in (last, *after) if isinstance(end, ast.Attribute)), "")
        for line in range(node.lineno, (node.end_lineno or node.lineno) + 1):
            sites.setdefault(line, {})[name, node.end_lineno, node.end_col_offset] = uncalled
    return sites
