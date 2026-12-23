"""What a module does that may set its own `__package__`, by Python's parse of it (bugs 0846 and 0933): the reference
evaluator's reading, asked by `rules.py`.

Each expression that leads to a module's names is judged from where it stands: the node that holds it. A module may set its
package whatever is spelled where it works on its own names by an expression that says so, hands a frame on, or takes names off
one thing and sets them in the same function. Any other way it may give itself names counts only where the project spells the name
(`spelled`). Nothing is run and nothing is matched as text.
"""

import ast
import pathlib
import warnings

NAME = "__package__"
FUNCTIONS = (ast.FunctionDef, ast.AsyncFunctionDef)
# What only reads a dictionary of names, and what writes into it.
ONLY_READS, WRITES = {"get", "keys", "items", "values", "copy"}, {"update", "setdefault", "__setitem__", "__ior__"}
BOUND = {"assigned", "imported", "parameter"}


class Reading:
    """`by_its_names`: whether the module may set it whatever is spelled; `spelled`: whether it spells the name where it may be
    set. A file that is not read may do both."""

    def __init__(self, path: str, facts=None):
        self.by_its_names = self.spelled = True
        try:
            with warnings.catch_warnings():
                warnings.simplefilter("ignore")
                self.tree = ast.parse(pathlib.Path(path).read_bytes())
        except (OSError, SyntaxError, ValueError, RecursionError, MemoryError):
            return
        if facts is None:
            return
        nodes = list(ast.walk(self.tree))
        self.over = {child: node for node in nodes for child in ast.iter_child_nodes(node)}
        self.resolved = {(read["line"], read["col"], tuple(read["parts"])): read["qualified"] for read in facts["references"]}
        self.spelled = binds(facts["scopes"]) or any(map(self.spells, nodes))
        self.by_its_names = any(map(self.reaches, nodes)) or self.copies(nodes) or self.hands_on_a_kept_frame(nodes)

    # What a node is, and what is around it.

    def spells(self, node) -> bool:
        if isinstance(node, ast.Attribute):
            return node.attr == NAME and not isinstance(node.ctx, ast.Load)
        if isinstance(node, ast.keyword):
            return node.arg == NAME
        return isinstance(node, ast.Constant) and isinstance(node.value, str) and NAME in node.value

    def name(self, node) -> str:
        """What a dotted name names as its facts say, `builtins.` left out; "" where that is not known."""
        parts, first = [], node
        while isinstance(first, ast.Attribute):
            parts, first = [first.attr, *parts], first.value
        if not isinstance(first, ast.Name):
            return ""
        parts, whole, more = [first.id, *parts], node, []
        while isinstance(self.over.get(whole), ast.Attribute) and isinstance(self.over[whole].ctx, ast.Load):
            whole = self.over[whole]
            more.append(whole.attr)
        read = self.resolved.get((first.lineno, first.col_offset, (*parts, *more))) or ""
        return read.removesuffix("".join(f".{each}" for each in more)).removeprefix("builtins.")

    def around(self, node):
        """Each function, class and lambda whose code a node is in, innermost first: not one that it is a decorator, a default, an
        annotation or a base of."""
        while node in self.over:
            child, node = node, self.over[node]
            if isinstance(node, ast.Lambda) and child is node.body or isinstance(node, (*FUNCTIONS, ast.ClassDef)) and child in node.body:
                yield node

    def function(self, node):
        """The function whose code a node is in, a lambda being its function's; the module's own code is one."""
        return next((each for each in self.around(node) if isinstance(each, FUNCTIONS)), self.tree)

    def whose_names(self, node):
        """What a node is the dictionary of names of: `x` of `x.__dict__` and `vars(x)`."""
        if isinstance(node, ast.Attribute) and node.attr == "__dict__":
            return node.value
        return node.args[0] if isinstance(node, ast.Call) and self.name(node.func) == "vars" and node.args else None

    # How it is used.

    def asked(self, node) -> bool:
        """Whether a node is only asked about: compared, tested, or a statement of its own."""
        over = self.over.get(node)
        if isinstance(over, (ast.If, ast.While, ast.IfExp, ast.Assert)):
            return over.test is node
        return isinstance(over, (ast.Compare, ast.Expr, ast.UnaryOp)) or isinstance(over, ast.BoolOp) and self.asked(over)

    def names_are_read(self, node) -> bool:
        over = self.over.get(node)
        if isinstance(over, ast.Subscript) and over.value is node:
            return isinstance(over.ctx, ast.Load) or is_another(over.slice)
        if isinstance(over, ast.Attribute):
            return over.attr in ONLY_READS
        return self.asked(node) or isinstance(over, ast.keyword) and over.arg is None

    def module_is_read(self, node) -> bool:
        over = self.over.get(node)
        if isinstance(over, ast.Attribute):
            return over.attr not in ("__dict__", "__setattr__") and (over.attr != NAME or isinstance(over.ctx, ast.Load))
        return self.asked(node)

    def frame_is_read(self, node) -> bool:
        """Or given to names alone, which are followed (`hands_on_a_kept_frame`)."""
        over = self.over.get(node)
        targets = over.targets if isinstance(over, ast.Assign) else [over.target] if isinstance(over, (ast.AnnAssign, ast.NamedExpr)) else []
        kept = bool(targets) and over.value is node and all(isinstance(target, ast.Name) for target in targets)
        return isinstance(over, ast.Attribute) or kept or self.asked(node)

    # The ways it may set its own.

    def reaches(self, node) -> bool:
        """Whether a node works on a module's names, or hands them on."""
        over = self.over.get(node)
        if isinstance(node, ast.Attribute) and node.attr in ("f_globals", "f_locals"):
            return not self.names_are_read(node)
        if isinstance(node, ast.Attribute) and node.attr == "f_back":
            return not self.frame_is_read(node)
        if not isinstance(node, (ast.Name, ast.Attribute)) or not isinstance(node.ctx, ast.Load):
            return False
        name, call = self.name(node), over if isinstance(over, ast.Call) and over.func is node else None
        if name in ("exec", "eval"):
            return True
        if name == "globals":
            return not (self.names_are_read(call) if call else self.asked(node))
        if name in ("locals", "vars"):
            at_the_top = next(self.around(node), None) is None
            return call is not None and not call.args and at_the_top and not self.names_are_read(call)
        if name in ("sys._getframe", "inspect.currentframe"):
            return not (self.frame_is_read(call) if call else self.asked(node))
        if name in ("importlib.import_module", "__import__"):
            given = [*call.args[:1], *(each.value for each in call.keywords if each.arg == "name")] if call else []
            return any(isinstance(each, ast.Name) and each.id == "__name__" for each in given)
        return name == "sys.modules" and self.modules_give_it(node, over)

    def modules_give_it(self, node, over) -> bool:
        """Whether `sys.modules` may give the module itself, by a name that is computed, to what does more than read it."""
        if isinstance(over, ast.Subscript) and over.value is node:
            return isinstance(over.ctx, ast.Load) and not is_text(over.slice) and not self.module_is_read(over)
        if not isinstance(over, ast.Attribute):
            return not self.asked(node)
        call = self.over.get(over)
        if isinstance(call, ast.Call) and call.func is over and call.args and over.attr in ("get", "pop", "setdefault"):
            return not is_text(call.args[0]) and not (over.attr != "setdefault" and self.module_is_read(call))
        return over.attr not in ("keys", "__contains__")

    def hands_on_a_kept_frame(self, nodes: list) -> bool:
        """Whether a name that is given a frame is itself handed on, in the function that gives it or one inside that."""
        kept = {}
        for node in nodes:
            is_frame = isinstance(node, ast.Attribute) and node.attr == "f_back" \
                or isinstance(node, ast.Call) and self.name(node.func) in ("sys._getframe", "inspect.currentframe")
            over = self.over.get(node)
            if is_frame and isinstance(over, (ast.Assign, ast.AnnAssign, ast.NamedExpr)) and over.value is node:
                targets = over.targets if isinstance(over, ast.Assign) else [over.target]
                kept.setdefault(self.function(node), set()).update(each.id for each in targets if isinstance(each, ast.Name))
        for function, names in kept.items():
            for node in ast.walk(function):
                if isinstance(node, (ast.Global, ast.Nonlocal)) and names & set(node.names):
                    return True
                read = isinstance(node, ast.Name) and node.id in names and isinstance(node.ctx, ast.Load)
                if read and not isinstance(self.over.get(node), ast.Attribute) and not self.asked(node):
                    return True
        return False

    def copies(self, nodes: list) -> bool:
        """Whether one function takes names off a thing and sets names that it computes."""
        setting = {self.function(node) for node in nodes if self.sets(node)}
        return any(self.takes(node) and self.function(node) in setting for node in nodes)

    def sets(self, node) -> bool:
        if isinstance(node, ast.AugAssign):
            return self.whose_names(node.target) is not None
        if isinstance(node, ast.Subscript):
            return not isinstance(node.ctx, ast.Load) and self.whose_names(node.value) is not None and not is_another(node.slice)
        if isinstance(node, (ast.Name, ast.Attribute)) and isinstance(node.ctx, ast.Load) and self.name(node) == "setattr":
            call = self.over.get(node)
            if not isinstance(call, ast.Call) or call.func is not node:
                return not self.asked(node)
            return len(call.args) < 2 or isinstance(call.args[0], ast.Starred) or not is_another(call.args[1])
        if not isinstance(node, ast.Call) or not isinstance(node.func, ast.Attribute):
            return False
        way = node.func.attr
        if way == "__setattr__":
            return not any(map(is_another, node.args[:2]))
        if way not in WRITES or self.whose_names(node.func.value) is None:
            return False
        if way in ("update", "__ior__"):
            return bool(node.args) or any(each.arg is None for each in node.keywords)
        return not node.args or not is_another(node.args[0])

    def takes(self, node) -> bool:
        thing = self.whose_names(node)
        if thing is None and isinstance(node, ast.Call) and self.name(node.func) in ("dir", "inspect.getmembers") and node.args:
            thing = node.args[0]
        over = self.over.get(node)
        if thing is None or self.asked(node) or isinstance(over, ast.Attribute) and over.attr in WRITES or isinstance(over, ast.AugAssign):
            return False
        if isinstance(over, ast.Subscript) and over.value is node and (not isinstance(over.ctx, ast.Load) or is_another(over.slice)):
            return False
        return not self.is_its_own(thing)

    def is_its_own(self, thing) -> bool:
        """Whether a name is the first parameter of the method it is read in, and nothing else is given to it."""
        if not isinstance(thing, ast.Name):
            return False
        function = self.function(thing)
        while function is not self.tree:
            given = function.args
            every = [*given.posonlyargs, *given.args]
            if any(each.arg == thing.id for each in (*every, *given.kwonlyargs, *filter(None, (given.vararg, given.kwarg)))):
                static = any(isinstance(each, ast.Name) and each.id == "staticmethod" for each in function.decorator_list)
                stored = any(isinstance(node, ast.Name) and node.id == thing.id and not isinstance(node.ctx, ast.Load)
                             and self.function(node) is function for node in ast.walk(function))
                is_a_method = isinstance(next(self.around(function), None), ast.ClassDef) and not static
                return bool(every) and every[0].arg == thing.id and is_a_method and not stored
            function = self.function(function)
        return False


def binds(scope: dict) -> bool:
    """Whether a scope, or one in it, binds the name."""
    here = any(symbol["name"] == NAME and BOUND & set(symbol["flags"]) for symbol in scope["symbols"])
    return here or any(map(binds, scope["children"]))


def is_text(node) -> bool:
    return isinstance(node, ast.Constant) and isinstance(node.value, str)


def is_another(node) -> bool:
    return is_text(node) and node.value != NAME
