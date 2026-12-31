"""eess-py's rules of calls and reads over projects made at random that run (plan 0686, task 39): each project is run by
Python, which says of every call what it calls and of every name read what it is (`rules.py`, `ran_as_named`), by
identity; the reference evaluator must say the same, and the engine what the evaluator says. The projects of
`random_rules.py` are made of imports and mostly do not run; these are made so that they do, of every way a module gives a
name another name: imports, assignments, `*` imports, modules that hand on what they take, in a package and not, and the
scopes a name is read in.

`random_rules.py` runs it. Each value a module holds is of a kind (a function of one text, the environment, a module), so that
what is written can be run. `rebinds`: a project where a name may be bound twice, whose reads the evaluator may say are
more than Python's run of them shows, for nothing says which binding is read (spike 0693).
"""

import pathlib
import random

NAMES = ("os.getenv", "os.environ", "sorted", "common.own")
MODULES = ("low", "mid", "pack.inner", "pack.outer", "top")


class Module:
    """One module made at random: its lines, what each of its names holds, and what it exports."""

    def __init__(self, rnd: random.Random, name: str, others: dict, rebinds: bool):
        self.rnd, self.name, self.others, self.rebinds = rnd, name, others, rebinds
        self.held, self.lines, self.used, self.count, self.late = {}, [], [], 0, []
        for _ in range(rnd.choice((2, 3, 4))):
            self.take()
        for _ in range(rnd.choice((2, 4, 6))):
            rnd.choice((self.assign, self.assign, self.assign, self.pair, self.walrus, self.by_function, self.import_by_function, self.import_in_a_class, self.tried, self.in_a_class, self.take))()
        self.run()

    def fresh(self) -> str:
        if self.rebinds and self.held and self.rnd.random() < 0.3:
            return self.rnd.choice(sorted(self.held))
        self.count += 1
        # No two modules make one name, so that one taken of another is bound once where nothing is to be bound twice.
        return f"{self.name.rpartition('.')[2][0]}{self.rnd.choice('abc')}{self.count}"

    def hold(self, name: str, kind) -> str:
        self.held[name] = kind
        return name

    def written(self, kind) -> str:
        """An expression of a kind, by a name the module holds."""
        ways = [name for name, held in self.held.items() if held == kind]
        for name, held in self.held.items():
            if held == "os":
                ways += [f"{name}.getenv"] * (kind == "call") + [f"{name}.environ"] * (kind == "environ")
            elif isinstance(held, dict):
                ways += [f"{name}.{inner}" for inner, other in held.items() if other == kind]
        return self.rnd.choice(sorted(ways)) if ways else None

    def take(self) -> None:
        rnd, other = self.rnd, self.rnd.choice(sorted(self.others)) if self.others else None
        package, _, module = (other or "").rpartition(".")
        # What a `*` import of it gives, a module it binds among them; a name is taken by its name only where it is no module.
        given = self.others.get(other, {})
        held = {name: kind for name, kind in given.items() if not isinstance(kind, dict)}
        asname = lambda: f" as {self.fresh()}" if rnd.random() < 0.6 else ""  # noqa: E731
        bound = lambda written, plain: written.rpartition(" as ")[2] if " as " in written else plain  # noqa: E731
        choice = rnd.choice(("os", "getenv", "environ", "own", "module", "from", "from", "star")) if other else rnd.choice(("os", "getenv", "environ", "own"))
        if choice == "os":
            written = f"import os{asname()}"
            self.hold(bound(written, "os"), "os")
        elif choice in ("getenv", "environ"):
            written = f"from os import {choice}{asname()}"
            self.hold(bound(written, choice), "call" if choice == "getenv" else "environ")
        elif choice == "own":
            written = f"from common import own{asname()}"
            self.hold(bound(written, "own"), "call")
        elif choice == "module":
            name = self.fresh()
            near = package and self.name.startswith(package + ".")
            written = rnd.choice((f"import {other} as {name}", f"from {'.' if near else package} import {module} as {name}" if package else f"import {other} as {name}"))
            self.hold(name, given)
        elif choice == "from" and held:
            name = rnd.choice(sorted(held))
            near = package and self.name.startswith(package + ".") and rnd.random() < 0.7
            written = f"from {'.' + module if near else other} import {name}{asname()}"
            self.hold(bound(written, name), held[name])
        else:
            if not self.rebinds and set(given) & set(self.held):
                return
            written = f"from {other} import *"
            self.held |= given
        self.lines.append(written)

    def assign(self) -> None:
        kind = self.rnd.choice(("call", "call", "environ", "os"))
        value = self.written(kind)
        if value:
            name = self.fresh()
            self.lines.append(self.rnd.choice((f"{name} = {value}", f"{name}: object = {value}", f"{name} = ({value})")))
            self.hold(name, kind)

    def pair(self) -> None:
        one, other = self.written("call"), self.written(self.rnd.choice(("call", "environ")))
        if one and other:
            names = self.fresh(), self.fresh()
            kind = "environ" if other in [w for w in (other,) if self.kind_of(other) == "environ"] else "call"
            if names[0] != names[1]:
                self.lines.append(f"{names[0]}, {names[1]} = {one}, {other}")
                self.hold(names[0], "call"), self.hold(names[1], kind)

    def kind_of(self, written: str):
        held = self.held
        for part in written.split("."):
            held = held[part] if isinstance(held, dict) else {"getenv": "call", "environ": "environ"}[part]
        return held

    def walrus(self) -> None:
        value = self.written("call")
        if value:
            name = self.fresh()
            self.lines.append(self.rnd.choice((f"if ({name} := {value}):\n    pass", f"[({name} := {value}) for _ in 'a']")))
            self.hold(name, "call")

    def by_function(self) -> None:
        value = self.written("call")
        if value:
            name, maker = self.fresh(), f"make{self.count}_{len(self.lines)}"
            self.lines.append(f"def {maker}() -> None:\n    global {name}\n    {name} = {value}\n\n\n{maker}()")
            self.hold(name, "call")

    def import_by_function(self) -> None:
        """An import that a function makes for its module, by `global`."""
        name, maker, taken = self.fresh(), f"load{len(self.lines)}", self.rnd.choice(("getenv", "environ"))
        self.lines.append(f"def {maker}() -> None:\n    global {name}\n    from os import {taken} as {name}\n\n\n{maker}()")
        self.hold(name, "call" if taken == "getenv" else "environ")

    def import_in_a_class(self) -> None:
        """An import that is the class's own, of a name the module may have too."""
        own = self.rnd.choice(sorted(self.held))
        self.lines.append(f"class Took{len(self.lines)}:\n    from os import environ as {own}\n    value = {own}['A']")

    def tried(self) -> None:
        """A builtin's name that a statement which does not run would bind: every call of it here is the builtin's."""
        self.lines.append(self.rnd.choice(("try:\n    sorted = not_there\nexcept NameError:\n    pass", "if not sorted:\n    sorted = not_there")))

    def in_a_class(self) -> None:
        value = self.written("call")
        if value:
            self.lines.append(f"class Held{len(self.lines)}:\n    inner = {value}\n    value = inner('A')")

    def run(self) -> None:
        """Calls and reads, in the scopes a name can be read in."""
        rnd, body = self.rnd, []
        for at in range(rnd.choice((3, 5, 7))):
            call, environ = self.written("call"), self.written("environ")
            use = rnd.choice([f"{call}('A')"] * bool(call) + [f"{environ}['A']", f"{environ}.get('A')"] * bool(environ) + ["sorted('ba')"])
            local = self.written("call")
            body += [rnd.choice((use, use, use, f"[{use} for _ in 'a']", f"(lambda: {use})()", f"def inner{at}():\n        return {use}\n    inner{at}()",
                                 *([f"mine{at} = {local}\n    mine{at}('A')", f"mine{at} = {local}\n    (lambda: mine{at}('A'))()"] if local else [])))]
        self.lines.append("def main() -> None:\n    " + "\n    ".join(body))

    def source(self) -> str:
        return "\n".join(self.lines) + "\n"


def shapes(rnd: random.Random) -> dict:
    """Modules of the shapes the reviews of task 93 found, each in a project of its own, made either way at random: what a
    belief that the engine and the evaluator share would read wrong, Python says. Each has a `main`."""
    made, flag = {}, rnd.choice(("True", "False"))
    shape = rnd.choice(("bound", "own", "star", "fails", "namespace"))
    if shape == "bound":
        # A package that binds the name of its own module to the module, or to another.
        made["sa.__init__"] = f"from . import mod\n\nif {flag}:\n    import os as mod\n"
        made["sa.mod"] = "def getenv(name: str) -> str:\n    return name\n"
        made["sau"] = "from sa import mod\n\n\ndef main() -> None:\n    mod.getenv('A')\n"
    elif shape == "own":
        # An `__init__` that reads its own module by the name the import of it gave.
        # By an import of a name of it, or by a `*` import that gives nothing (asyncio's own `__init__` does so).
        taken = rnd.choice(("from .legacy import x", "from .legacy import *"))
        made["sb.__init__"] = f"{taken}\n\n\ndef main() -> None:\n    legacy.getenv('A')\n"
        made["sb.legacy"] = rnd.choice(("from os import getenv\n", "def getenv(name: str) -> str:\n    return name\n")) + "x = 1\n__all__ = ['x']\n"
        made["sbu"] = "import sb\n\n\ndef main() -> None:\n    sb.main()\n"
    elif shape == "star":
        # A `*` import that is not read, before or after the module's own binding.
        made["sc_lib"] = "import os\n\n__all__ = [name for name in ('getenv',)]\nfrom os import getenv\n"
        own, star = "def getenv(name: str) -> str:\n    return name\n", "from sc_lib import *\n"
        made["sc"] = (own + star if flag == "True" else star + own) + "\n\ndef main() -> None:\n    getenv('A')\n"
    elif shape == "fails":
        # An import that may fail, beside a definition of the name.
        # One that is there, one that is not, and one that is there and raises as it is imported.
        module = rnd.choice(("os", "sd_missing", "sd_broken"))
        made["sd_broken"] = "from os import getenv\n\nraise ImportError('not here')\n"
        made["sd"] = (f"def getenv(name: str) -> str:\n    return name\n\n\ntry:\n    from {module} import getenv\nexcept ImportError:\n    pass\n"
                      "\n\ndef main() -> None:\n    getenv('A')\n")
    else:
        # A module of a namespace package.
        made["se.a"] = rnd.choice(("from os import getenv\n", "def getenv(name: str) -> str:\n    return name\n"))
        made["seu"] = "import se.a\n\n\ndef main() -> None:\n    se.a.getenv('A')\n"
    return made


# What the name of a definition begins with that nobody names: neither another, nor its own body, which reads what it defines itself.
QUIET = "quiet"


class Bodies:
    """Definitions within definitions, one to three deep, each of which is read in the body that defines it, by its own name (bug
    1277): what that body names is the inner one, and nothing around it. `names`: those that a rule can ask for, the outer first."""

    def __init__(self, rnd: random.Random):
        self.rnd, self.names, self.lines, self.runs = rnd, [], [], []
        for at in range(rnd.choice((2, 3, 4))):
            is_class, is_quiet = rnd.random() < 0.6, at == 0 or rnd.random() < 0.5
            name = f"{QUIET if is_quiet else 'said'}{at}"
            self.lines += [*self.define(name, "", is_class, rnd.choice((1, 2, 3)), itself=None if is_quiet else name), "", ""]
            # It is run without a name of it, where nobody is to name it.
            taken = f"globals()['{name}']" if is_quiet else name
            self.runs.append(f"{taken}().says()" if is_class else f"{taken}('A')")

    def define(self, name: str, within: str, is_class: bool, depth: int, itself: str | None) -> list:
        """The lines of one, which reads what it defines; and, by `itself`, its own name where that is seen from its body."""
        rnd, path = self.rnd, f"{within}.{name}"
        self.names.append(path.removeprefix("."))
        inner, inner_is_class = f"{rnd.choice(('Inner', 'Held'))}{depth}", rnd.random() < 0.6
        # What a function defines has no name that a rule can write.
        asked = self.names.copy()
        body = self.define(inner, path, inner_is_class, depth - 1, None) if depth else []
        self.names = self.names if is_class else asked
        used = rnd.sample([inner, f"{inner}('A')" if not inner_is_class else f"{inner}()", *([f"{inner}.limit"] * inner_is_class)], 2) if depth else []
        if is_class:
            says = ["def says(self) -> object:", f"    return {itself or 1}"]
            body = ["limit = 1", *body, *(f"use{at} = {use}" for at, use in enumerate(used)), *says]
        else:
            body = [*body, *used, *([f"if name == 'B':\n        {itself}('A')", itself] if itself else []), "return name"]
        return [f"class {name}:" if is_class else f"def {name}(name: str = 'A') -> str:", *(f"    {line}" for line in body)]

    def source(self) -> str:
        return "\n".join(self.lines) + "\ndef main() -> None:\n" + "".join(f"    {run}\n" for run in self.runs)


def write(base: pathlib.Path, seed: str) -> dict:
    """Makes a project under `base`, and says how it is run and what is asked of it."""
    rnd = random.Random(seed)
    rebinds = rnd.random() < 0.25
    # `common` binds `gone` only by an import that `wide`'s own path may serve, and `cond` only under a condition, which rules ask
    # for by name (bugs 0844 and 0848).
    others, sources = {}, {"common": "def own(name: str) -> str:\n    return name\n\n\ntry:\n    from wide.nothere import gone\nexcept ImportError:\n    pass\nif not __name__:\n    cond = 1\n\n\n"
                                     "def main() -> None:\n    own('A')\n", "pack.__init__": "",
                           "wide.__init__": "from pkgutil import extend_path\n__path__ = extend_path(__path__, __name__)\n",
                           # A call made between two `*` imports that each give its name, which runs before the second (bug 0849).
                           "twin_one": "def util() -> None:\n    pass\n", "twin_two": "def util() -> None:\n    pass\n",
                           "twin_call": "from twin_one import *\n\nutil()\nfrom twin_two import *\n\n\ndef main() -> None:\n    pass\n"}
    for name in MODULES:
        made = Module(rnd, name, dict(others), rebinds)
        sources[name] = made.source()
        # What another may take of it: what a `*` import gives, every name it binds, a module too, for Python's `*` takes each
        # (bugs 0762 and 0770: a name bound again to a module was given as what it held before). `__all__` lists no module.
        others[name] = dict(made.held)
        named = sorted(held for held, kind in made.held.items() if not isinstance(kind, dict))
        if rnd.random() < 0.2 and named:
            listed = rnd.sample(named, rnd.randint(1, len(named)))
            sources[name] = f"__all__ = {listed!r}\n" + sources[name]
            others[name] = {held: kind for held, kind in others[name].items() if held in listed}
    extra = shapes(rnd) if rnd.random() < 0.5 else {}
    sources |= extra
    # From a seed of its own, so that every other module is made as before.
    bodies = Bodies(random.Random(f"{seed}-bodies"))
    sources["bodies"] = bodies.source()
    mains = [name for name, source in extra.items() if "def main()" in source and not name.endswith("__init__") and "." not in name]
    sources["start"] = "\n".join(f"import {name}" for name in ("common", "twin_call", "bodies", *MODULES, *mains)) + "\n\n\ndef main() -> None:\n" + "".join(
        f"    {name}.main()\n" for name in ("common", "twin_call", "bodies", *MODULES, *mains))
    for name, source in sources.items():
        path = base / "runs" / (name.replace(".", "/") + ".py")
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(source, encoding="utf-8")
    return {"root": "runs", "main": "start", "names": [*NAMES, "twin_one.util", *(f"bodies.{name}" for name in bodies.names)], "limits": [], "wider": [name.rpartition(".")[2] for name in MODULES] if rebinds else []}
