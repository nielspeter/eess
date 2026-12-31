"""What the names of a project's code mean, for the reference evaluator of eess-py's rules (`rules.py`; plan 0686, tasks 39
and 93; spike 0759). Never shipped, and never eess-py-native's walk, which asks backwards from what a rule asks for.

It goes forwards: each name is given the things that its imports, its assignments and the modules of the project give it, and
what is taken of a thing is looked up or written after it, again and again until nothing new comes. Only what can matter is
kept of a thing: the names of it that what the rule asks for begins with, the module that it is, and else that it is another.
So there are finitely many, and a loop (`node = node.next`) ends.

Beside the verdict, why a name is not known is read from where its ways part (`Meaning.why`), and the first by its words said.
"""

import collections
import os

# What a name may be: the names of it that what is asked for begins with, the module it is or none, whether it may be
# something else instead, whether it counts as another where it is none of what is asked for, and the names that it was come
# to by: where one of those is asked for, that is what it is. `ours`: the classes and functions of the project's that it is one
# of, each by its file and its qualname, and `others` what else it may be: `("named", name)`, a dotted name that lies in no module of the
# project that is read; `("perhaps", name)`, the builtin that it is where a condition does not hold, which is nothing against the rest; `("unread", module)`, what a module of the project gives that is found and not read; `("of", path, name, taken)`, what a file has by a name
# and no `class` statement says, with what is taken of it; `("local", name, taken)`, the same of a name of a function's or a class's own; and `TOO_MANY` alone where they
# are more than `TOLD`, for a loop may take of a name without end. For a rule that goes on from those.
# On the way more are kept, for one of them may be what is asked for, and is then no other.
# `builtin`: that it is that builtin, which is told though it counts for nothing.
TOLD, MOST_KEPT, TOO_MANY = 16, 64, ("too many",)
Thing = collections.namedtuple("Thing", "names module doubted counts by ours others starred builtin", defaults=[frozenset(), frozenset(), False, False])
# One way that a name is given what it is: what it leads to, (`("dotted", name)`, `("itself", names)` or `("read", at)`),
# whether it is doubted, whether it counts, and why it is doubted.
Way = collections.namedtuple("Way", "to doubted counts why")
# A module nobody knows that a name is taken from: whether its name may settle what it is not, why, the parts taken of it, the
# last of them, and whether that is a module that is found, whose package may bind it to another.
# `lacked`: where nothing holds the module, what a rule of imports says of it, and what to do where the project bears its name.
# `unread`: the module is one of the project's that is found and not read, and may give any name, whatever is asked for.
Gap = collections.namedtuple("Gap", "module missing why parts last of_a_module lacked unread", defaults=[None, False])
# What a binding says: its ways, the gaps, whether it may be what none of them says, why it is not known which of several it
# is, whether it may be a value, and the classes and functions it may be, each by its file and its qualname.
# `starred`: what it is where nothing but a `*` import of a module that is not found may give it, its name in each such module.
Ways = collections.namedtuple("Ways", "ways gaps rest parted value defined starred", defaults=[()])
NOTHING = {"things": frozenset(), "gaps": frozenset(), "defined": frozenset(), "value": False}
OTHER = Thing(frozenset(), None, False, True, frozenset())
# Each word the facts write of how a name is looked up and what binds it: another stops the recording (the engine reads one as
# not known).
LOOKUPS = {None, "fast", "cell", "free", "global", "name", "class_or_global", "class_or_free"}
BINDINGS = {("import", None), ("import", "relative-import"), ("import", "imported-twice"), ("local", None), ("none", None), ("none", "star-import")}
# Why a name is not known, where no statement of the source says.
MORE = "it may be more than one thing"
# A name longer than this that the project's modules take one from is not looked at: no case has one, and the recording stops.
LONGEST = 24


def may_be_starred(name: str) -> str:
    """Why a name that a `*` import may bind is not known, and what would say it."""
    return f"a `*` import may bind `{name}`; import each name that the module takes"


def listed(names) -> str:
    """Some names as a reason lists them."""
    each = [f"`{name}`" for name in sorted(names)]
    return " and ".join(each) if len(each) < 4 else f"{', '.join(each[:2])} and {len(each) - 2} others"


def named_by(row: dict, module: str) -> str:
    """What an import of a module names by the name it binds."""
    return f"{module}.{row['name']}" if row["kind"] == "from" else module if row["asname"] else module.partition(".")[0]


# In the name of what a class's or a function's own body defines, between what is around it and its own name (`app.Outer:Inner`):
# whoever reads it in that body names `Inner`, and what is taken of that, and never `app.Outer`.
UNNAMED = ":"


def plain(name: str) -> str:
    """`builtins.x` and `x` are one name; and one that a body defines, as a rule writes it."""
    return name.replace(UNNAMED, ".").removeprefix("builtins.")


def beginnings(name: str) -> list:
    """A dotted name and each it starts with, the longest first; of one that a body defines, those from its own name on."""
    around, _, said = name.rpartition(UNNAMED)
    parts = said.split(".")
    return [".".join(filter(None, [around, *parts[:n]])) for n in range(len(parts), 0, -1)]


def taken_of(other: tuple, part: str) -> tuple:
    """What is taken by a name of what else a name may be (`Thing.others`)."""
    if other[0] in ("unread", *TOO_MANY):
        return other
    *of, name = other
    return *of, ".".join(filter(None, [name, part]))


def up_to(most: int, things) -> frozenset:
    """Some things, each with what else a name may be, or with no more than that these are many: a loop that takes a name apart has no
    end to tell. Those that are not told are not counted."""
    every = frozenset().union(*(thing.others for thing in things if thing.counts or thing.builtin))
    return frozenset(thing._replace(others=frozenset([TOO_MANY] if thing.others else [])) for thing in things) if TOO_MANY in every or len(every) > most else frozenset(things)


def certain(ways: Ways) -> int:
    return sum(way.counts and not way.doubted for way in ways.ways)


class Asked:
    """What a rule asks for: each name that a name of the code may have for one of them, the certain with which it is, the
    doubted with why; and every name one of them begins with."""

    def __init__(self, whole: bool, sure: dict, doubted: dict):
        self.whole, self.sure = whole, sure
        self.doubted = {name: why for name, why in doubted.items() if name not in sure}
        every = {form for name in (*sure, *doubted) for form in (name, *([] if "." in name else [f"builtins.{name}"]))}
        self.begin = {begin for name in every for begin in beginnings(name)}

    def is_one(self, name: str) -> bool:
        return plain(name) in self.sure or plain(name) in self.doubted

    def kept(self, name: str):
        """What is kept of a name: itself where one that is asked for begins so; where what is under one is asked for too,
        that one."""
        if self.whole:
            over = next((begin for begin in beginnings(name) if self.is_one(begin)), None)
            if over:
                return over
        return name if name.replace(UNNAMED, ".") in self.begin else None


class Meaning:
    """What the names of a project mean under one order of the roots, where `asked` is asked for."""

    def __init__(self, project, reading, asked: Asked, tells: bool = False):
        # `tells`: what else a name may be is told (`Thing.others`), which only a rule that goes on from it asks.
        self.project, self.reading, self.asked, self.tells = project, reading, asked, tells
        self.known, self.ways_known, self.firsts = {}, {}, {}

    # The bindings.

    def node(self, read: dict, path: str, own, as_written: bool) -> tuple:
        """A read's first name, by all that says what it is."""
        if read["lookup"] not in LOOKUPS or (read["bound"], read["declined"]) not in BINDINGS:
            raise SystemExit(f"a binding the evaluator does not read: {read['lookup']}, {read['bound']}, {read['declined']}")
        key = ("read", path, read["parts"][0], tuple(read["imports"]), tuple(read.get("aliases", ())), read["bound"], read["declined"],
               read["lookup"] in ("fast", "cell", "free", "class_or_free") or bool(read.get("in_its_class")), tuple(read.get("own_defs", ())), bool(read.get("opaque")), bool(read.get("value")), as_written,
               tuple(read.get("held", ())), bool(read.get("held_alone")))
        self.firsts.setdefault(key, own)
        return key

    def ways(self, node: tuple) -> Ways:
        if node not in self.ways_known:
            self.ways_known[node] = self.of_a_read(node) if node[0] == "read" else self.of_a_module(node)
        return self.ways_known[node]

    def of_a_read(self, node: tuple) -> Ways:
        """What gives a name what it is, as a file reads it."""
        _, path, first, imports, aliases, bound, declined, inner, own_defs, opaque, value, as_written, held, held_alone = node
        project, own, facts = self.project, self.firsts[node], self.project.read_at_path(path)
        # A name given what a call that imports a module by name returns is the module, as `import m as k` binds it, where the
        # call is such a function for certain and writes the name out (bug 1009); what any other call gives it is what no name
        # says, beside that, as for a name that an import binds and a call gives a value too.
        holds, doubts = self.held(project.held(held, first, facts, path, own))
        opaque, value = (False, False) if holds and held_alone and len(holds) == len(held) else (opaque, value)
        ways, gaps, rest, parted = [], [], False, None
        starred = not inner and any(row["name"] == "*" for row in facts["imports"])
        if bound in ("local", "import") and not inner and project.may_be_the_builtin(path, facts, first):
            # Where an import may fail, the builtin is what the name is then: it counts against the import.
            fails = bound == "import" and all(facts["imports"][at]["try_import_error"] for at in imports)
            ways.append(Way(("itself", (first,)), True, fails, f"`{first}` is bound only where a condition holds, and is the builtin where it does not"))
        assigned = Way(None, False, True, None)
        itself = Way(("itself", (first,)), False, not aliases and not holds, None)
        if bound == "import":
            names, past = set(), []
            for row in (project.located(facts["imports"][at], path, own) for at in imports):
                module = project.absolute(row, path, own)
                if module is None:
                    past.append(row["name"])
                    continue
                gaps += self.gaps(row, row["name"], path)
                names.add(named_by(row, module))
            if past:
                rest, parted = True, f"`{first}` is imported past the top-level package"
                gaps += [self.past(parted, name) for name in past]
            elif len(names) > 1:
                parted = f"`{first}` is imported as " + " and ".join(f"`{name}`" for name in sorted(names))
            ways += [Way(("dotted", name), False, True, None) for name in sorted(names)]
            if starred:
                why = f"`{first}` is imported, and a `*` import binds it too"
                held = self.stars(path, facts, own, first)
                gaps += self.of_the_unread(held, first, "is imported")
                ways += [Way(("dotted", name), True, False, why) for name in self.given_by_stars(held, first)]
            defined = not inner and any(each["qualname"] == first for each in facts["defs"])
            if all(facts["imports"][at]["try_import_error"] for at in imports):
                # An import that may fail does not beat what else binds the name (`def loads`, then `try: from _speedups import loads`).
                if defined:
                    ways.append(Way(("itself", tuple(f"{name}.{first}" for name in sorted(project.module_names_of(path)))), False, True, None))
                if defined or aliases:
                    parted = f"`{first}` is imported where the import may fail, and bound otherwise too"
            else:
                # An import is what the name is, whatever else binds it (spike 0693).
                assigned = Way(None, True, False, f"`{first}` is imported, and assigned too")
        elif declined == "star-import":
            held, why = self.stars(path, facts, own, first), may_be_starred(first)
            gaps += held["gaps"]
            if held["past"]:
                rest, parted = True, why
                gaps.append(self.past(why, first))
            if held["may fail"]:
                ways.append(Way(("itself", (first,)), True, False, f"`{held['may fail']}` binds `{first}` only where a condition holds, and it is the builtin where it does not"))
            if held["past"] or held["perhaps"] or len(held["sure"]) > 1:
                ways += [Way(to, True, True, why) for to in [("itself", (first,)), *(("dotted", name) for name in (*held["sure"], *held["perhaps"]))]]
            else:
                own_module = None if held["sure"] else self.own_module(path, first, bound)
                ways += [Way(("dotted", name), False, True, None) for name in held["sure"]] or [Way(("dotted", own_module), False, True, None) if own_module else itself]
        elif self.own_module(path, first, bound):
            ways.append(Way(("dotted", self.own_module(path, first, bound)), False, True, None))
        else:
            of_the_module = bound == "local" and not inner
            names = [f"{name}.{first}" for name in sorted(project.module_names_of(path))] if of_the_module else []
            # What a class's body defines is `module.Outer.Inner`; what a function does has a name that no rule can write.
            its_own = sorted({UNNAMED.join(f"{name}.{facts['defs'][at]['qualname']}".rsplit(".", 1)) for at in own_defs for name in project.module_names_of(path)})
            if of_the_module and its_own:
                parted = f"`{first}` is the class's own where a condition holds, and the module's where it does not"
                ways.append(itself._replace(to=("itself", tuple(its_own))))
            else:
                names += its_own
            names += [first] if bound == "none" or opaque or as_written else []
            # In a file that no module's name is of, a definition has no name, and is one all the same.
            ways += [itself._replace(to=("itself", tuple(names)))] if names or of_the_module or own_defs else []
            if of_the_module and starred:
                # Which of the two it is turns on their order, which is not read.
                why = f"`{first}` is bound here, and a `*` import binds it too"
                held = self.stars(path, facts, own, first)
                gaps += self.of_the_unread(held, first, "is bound here")
                ways += [Way(("dotted", name), True, True, why) for name in self.given_by_stars(held, first)]
        ways += [assigned._replace(to=("read", (path, own, at))) for at in aliases]
        for row in (project.located(row, path, own) for row in holds):
            gaps += self.gaps(row, None, path)
            ways.append(assigned._replace(to=("dotted", named_by(row, project.absolute(row, path, own)))))
        if parted is None and certain(Ways(ways, (), False, None, False, False)) > 1:
            given = listed({facts["references"][at]["name"] for at in aliases} | {row["module"] for row in holds})
            parted = f"`{first}` is given by a `*` import, and assigned {given}" if declined else f"`{first}` is assigned {given}"
        for row in doubts:
            located = project.located(row, path, own) if "doubt" in row else None
            gaps += self.gaps(located, None, path) if located else []
            self.add_doubt(ways, gaps, first, row, named_by(row, project.absolute(located, path, own)) if located else None)
        defined = {facts["defs"][at]["qualname"] for at in own_defs} | {each["qualname"] for each in facts["defs"] if not inner and each["qualname"] == first}
        return Ways(ways, gaps, rest, parted, value, frozenset((path, name) for name in defined))

    def of_a_module(self, node: tuple) -> Ways:
        """What gives a name of a module of the project what it is, as others take it: each statement that binds it may."""
        _, module, first = node
        project, over = self.project, self.reading.known(module)
        facts, path = project.source_of(over), over["path"]
        names, reads, gaps, past = set(), [], [], []
        for each in facts["imported"]:
            if each["name"] == first:
                row = facts["imports"][each["import"]]
                absolute = project.absolute_in(row, over)
                if absolute is None:
                    past.append(row["name"])
                    continue
                gaps += self.gaps(project.asked_of(row, over, self.reading), row["name"], path)
                names.add(named_by(row, absolute))
        # What the module binds itself is no star's, what a `__getattr__` serves is from anywhere, and nobody knows what is past
        # the top-level package.
        unread, from_anywhere = [], any(project.binds_by_a_statement(facts, name) for name in (first, "__getattr__"))
        for row in facts["imports"]:
            absolute = project.absolute_in(row, over) if row["name"] == "*" else None
            from_anywhere = from_anywhere or row["name"] == "*" and absolute is None
            answer = self.reading.find(absolute) if absolute else None
            gives = (project.star_gives(answer, first, self.reading, (None, row["line"])) if answer["found"] == "file" else
                     False if answer["found"] == "namespace" else None) if answer else False
            gives = project.compiled_gives(absolute, first) if gives is None and absolute else gives
            if gives:
                names.add(f"{absolute}.{first}")
            elif gives is None:
                unread.append((f"{absolute}.{first}", answer["found"] == "file"))
        ways = [Way(("dotted", name), False, True, None) for name in sorted(names)]
        for alias in facts["aliases"]:
            if alias["name"] == first:
                ways.append(Way(("read", (path, project.name_of(path), alias["reference"])), False, True, None))
                names.add(facts["references"][alias["reference"]]["name"])
        # What calls that import a module by name give it is the module, as the module's own code reads it (bug 1009).
        held, doubts = self.held(project.held([each["call"] for each in facts.get("held", ()) if each["name"] == first], first, facts, path, project.name_of(path)))
        for row in held:
            gaps += self.gaps(project.asked_of(row, over, self.reading), None, path)
            ways.append(Way(("dotted", named_by(row, project.absolute_in(row, over))), False, True, None))
            names.add(named_by(row, project.absolute_in(row, over)))
        defined = any(each["qualname"] == first for each in facts["defs"])
        if defined and ways:
            # A class or a function of the module's own beside what else binds the name is one of them too.
            ways.append(Way(("itself", (f"{module}.{first}",)), False, True, None))
            names.add(f"{module}.{first}")
        rest, parted, starred = False, None, ()
        if past:
            rest, parted = True, f"`{module}` imports `{first}` past the top-level package"
            gaps += [self.past(parted, name) for name in past]
        elif len(ways) > 1:
            parted = f"`{module}` takes `{first}` from {listed(names)}"
        elif not ways:
            rest, why = True, project.not_said(over, first, self.reading)
            gaps += [Gap(f"{module}.{first}", False, why, frozenset([first]), first, False)] if why else []
            # What a `*` import of a module that nothing holds gives it, which may be all of it.
            stars = (project.asked_of(row, over, self.reading) for row in facts["imports"] if row["name"] == "*")
            gaps += [gap for row in stars for gap in self.gaps(row, first, path) if gap.lacked]
            starred = () if from_anywhere or any(followed for _, followed in unread) else tuple(name for name, _ in unread)
        defined = any(each["qualname"] == first for each in facts["defs"])
        # What a `*` import that is not read may give: where nothing else gives the name, what nothing holds is a gap already.
        otherwise = bool(ways or defined or first in facts["values"])
        ways += [Way(("dotted", name), True, False, may_be_starred(first)) for name, followed in unread if otherwise or followed]
        for row in doubts:
            gaps += self.gaps(project.asked_of(row, over, self.reading), None, path) if "doubt" in row else []
            self.add_doubt(ways, gaps, first, row, named_by(row, project.absolute_in(row, over)) if "doubt" in row else None)
        return Ways(ways, gaps, rest, parted, first in facts["values"], frozenset([(project.source_path(over), first)] if defined else []), starred)

    @staticmethod
    def held(rows: list) -> tuple:
        """What calls that may import a module by name give a name: the imports that they make for certain, and what the others say."""
        return [row for row in rows if "doubt" not in row and "not_known" not in row], [row for row in rows if "doubt" in row or "not_known" in row]

    @staticmethod
    def add_doubt(ways: list, gaps: list, first: str, row: dict, module) -> None:
        """Adds what a call gives a name that may import a module by name and is not known to: the module, in doubt, where which
        function the call is of is not known, said as for a call of that function itself; and that what is taken of the name may be
        anything, where the call does not write all that Python reads the module from."""
        if module is None:
            # It is a module, whichever: what is not known is what is taken of it.
            gaps.append(Gap(first, False, row["not_known"], frozenset(), None, False, None, True))
        elif not any(way.to == ("dotted", module) for way in ways):
            ways.append(Way(("dotted", module), True, True, row["doubt"]))

    def own_module(self, path: str, first: str, bound):
        """The module of a package's own that a name of its `__init__` that nothing binds is: importing a submodule binds its name
        in the package."""
        if bound != "none" or os.path.basename(path) != "__init__.py" or first in self.project.environment["builtin_names"]:
            return None
        names = (f"{name}.{first}" for name in sorted(self.project.module_names_of(path)))
        return next((name for name in names if self.reading.find(name)["found"] in ("file", "namespace")), None)

    @staticmethod
    def past(why: str, name) -> Gap:
        return Gap("", False, why, frozenset([name] if name else []), name, False)

    def gaps(self, row: dict, part, path: str) -> list:
        return [Gap(module, missing, why, frozenset([part] if part else []), part, False, lacked)
                for module, missing, why, lacked in self.project.not_known(row, self.reading, path)]

    @staticmethod
    def of_the_unread(held: dict, first: str, how: str) -> list:
        """Why a name that the module binds itself is not known where a `*` import takes of a module of the project that is not
        read: which of the two it is turns on their order, which is not read, as for a module that is read and binds the name."""
        return [Gap(module, False, f"`{first}` {how}, and a `*` import of `{module}`, a module of the project that is not read, may bind it too; "
                    "correct the file, or run the rules on the Python that it is written for", frozenset([first]), first, False, None, True)
                for module in held["unread"]]

    @staticmethod
    def given_by_stars(held: dict, first: str) -> list:
        """Every name the `*` imports may give, for certain or not: but not what a module that is not read may, which `of_the_unread`
        says."""
        unread = {f"{module}.{first}" for module in held["unread"]}
        return [name for name in (*held["sure"], *held["perhaps"]) if name not in unread]

    def stars(self, path: str, facts: dict, own, first: str) -> dict:
        """What the `*` imports of a file may give a name: for certain, or where one is not read."""
        project, held = self.project, {"sure": set(), "perhaps": [], "unread": [], "gaps": [], "past": False, "may fail": None}
        is_builtin = first in project.environment["builtin_names"]
        always = not is_builtin
        for row in facts["imports"]:
            if row["name"] != "*":
                continue
            located = project.located(row, path, own)
            module = project.absolute(located, path, own)
            if module is None:
                held["past"] = True
                continue
            answer = self.reading.answer(located, path)
            # `wide_names.py` asks each module of the standard library on each Python that none but `builtins` gives either.
            of_python = answer["found"] in ("builtin", "frozen", "stdlib") or answer["found"] == "file" and project.owner(answer) == "stdlib"
            if of_python and module == "builtins" and is_builtin:
                held["sure"].add(f"builtins.{first}")
                always = True
            elif not (of_python and first in ("Exception", "BaseException")):
                held["gaps"] += self.gaps(located, first, path)
                binds = project.star_gives(answer, first, self.reading, (None if row["function"] else path, row["line"])) if answer["found"] == "file" else (
                    False if answer["found"] == "namespace" else None)
                if binds is None:
                    binds = project.compiled_gives(module, first)
                    always = always or binds is True
                if binds is None and answer["found"] == "file" and project.source_is_unread(answer):
                    # A source of the project that nobody could read may give any name, as a module that is read and binds it does.
                    held["unread"].append(module)
                if binds is None:
                    held["perhaps"].append(f"{module}.{first}")
                elif binds:
                    held["sure"].add(f"{module}.{first}")
                    # A builtin's name that the module binds only where a condition holds is the builtin where it does not.
                    always = always or project.always_gives(answer, first)
                    held["may fail"] = held["may fail"] or module
        return {**held, "sure": sorted(held["sure"]), "may fail": None if always else held["may fail"]}

    def told(self, others) -> frozenset:
        return frozenset(others) if self.tells else frozenset()

    def path_of(self, node: tuple) -> str:
        """The file that a name is of: that reads it, or that is the module it is taken of."""
        return node[1] if node[0] == "read" else self.reading.known(node[1])["path"]

    # What they come to.

    def names_of(self, names) -> frozenset:
        return frozenset(filter(None, map(self.asked.kept, names)))

    def lies(self, name: str) -> tuple:
        """Where a dotted name lies: a `module`, a name `in` one of the project's, or `elsewhere`; with the module's name where it is
        in one of the project's that is found and not read (it does not parse, or is not UTF-8), which may give it anything
        (bugs 1000 and 1006)."""
        known, parts = self.reading.known, name.split(".")
        if known(name).get("found") in ("file", "namespace"):
            package, _, last = name.rpartition(".")
            over = known(package)
            return "module", ("of", package, last) if over.get("found") == "file" and self.project.source_of(over) else None
        module = next((module for module in beginnings(name)[1:] if known(module).get("found") == "file"), None)
        if module is None or self.project.source_of(known(module)) is None:
            return "elsewhere", module if module and self.project.source_is_unread(known(module)) else None
        first, *rest = parts[module.count(".") + 1:]
        return "in", (("of", module, first), tuple(rest))

    def besides(self, bound, module: str) -> tuple:
        """Whether a package binds the name of a module of its own to anything but the module, and whether to the module too."""
        ways = self.ways(bound).ways if bound is not None else []
        return any(way.to != ("dotted", module) for way in ways), any(way.to == ("dotted", module) for way in ways)

    def solve(self, start: tuple) -> dict:
        """What a node means, with what each other that it turns on does: looked at again, the last met first, until nothing
        changes."""
        if start in self.known:
            return self.known[start]
        held, order = {start: NOTHING}, [start]

        def get(node):
            if node in self.known:
                return self.known[node]
            if node not in held:
                held[node] = NOTHING
                order.append(node)
            return held[node]

        for node in order:
            held[node] = self.look(node, get)
        while True:
            before = len(order), dict(held)
            for node in reversed(order.copy()):
                held[node] = self.look(node, get)
            for node in order[before[0]:]:
                held[node] = self.look(node, get)
            if before == (len(order), held):
                break
        self.known |= held
        return held[start]

    def look(self, node: tuple, get) -> dict:
        """What a node means, by what is known of the others."""
        out = {"things": set(), "gaps": set(), "defined": set(), "value": False}

        def add(held, doubted=False, counts=True, by=frozenset(), builtin=False):
            out["things"] |= {thing._replace(doubted=thing.doubted or doubted, counts=thing.counts and counts, by=thing.by | by, builtin=thing.builtin and counts or builtin) for thing in held["things"]}
            out["gaps"] |= held["gaps"]
            out["defined"] |= held["defined"]
            out["value"] = out["value"] or held["value"]

        if node[0] == "dotted":
            names = self.names_of(self.project.spelled(node[1], self.reading))
            lies, at = self.lies(node[1])
            if lies == "module":
                besides, itself = self.besides(at, node[1])
                if at and (besides or self.ways(at).gaps):
                    held = get(at)
                    add({**(held if besides else NOTHING), "gaps": {gap._replace(of_a_module=True) for gap in held["gaps"]}}, by=names | {node[1]})
                # Where the package binds it to the module too, the module counts against what else it is bound to.
                out["things"].add(Thing(names, node[1], besides and not itself, not besides or itself, frozenset()))
                # It is asked for by its own name all the same.
                out["things"] |= {Thing(names, None, False, False, frozenset())} if besides and names else set()
            elif lies == "in":
                held = get(at[0])
                for part in at[1]:
                    held = self.taken(held, part, get)
                add(held, by=names)
                out["things"] |= {Thing(names, None, False, False, frozenset())} if names else set()
            else:
                what = ("unread", at) if at else ("named", node[1])
                out["things"].add(Thing(names, None, False, True, frozenset(), others=self.told([what])))
                if at:
                    last = node[1].rpartition(".")[2]
                    why = f"`{at}`, which it comes from, is a module of the project that is not read; correct the file, or run the rules on the Python that it is written for"
                    out["gaps"].add(Gap(at, False, why, frozenset([last]), last, False, None, True))
        else:
            ways = self.ways(node)
            # What the file has by the name, which no `class` statement of it says.
            here = self.told([("local", node[2], "") if node[0] == "read" and node[7] else ("of", self.path_of(node), node[2], "")])
            its_own = ways.value or node[2] not in self.project.environment["builtin_names"]
            by = self.names_of(name for way in ways.ways if way.to[0] == "itself" and not way.doubted for name in way.to[1])
            # A name that only a `*` import binds is what the module that is taken all of has, and nothing of this file's; one that is a
            # builtin's too is that where the module has not.
            of_a_star = (node[0] == "read" and node[2] not in self.project.environment["builtin_names"] and node[6] == "star-import" and any(way.counts and way.to[0] != "itself" for way in ways.ways)
                         and not self.project.binds_by_a_statement(self.project.read_at_path(node[1]), node[2]))
            for way in ways.ways:
                if way.to[0] == "itself" and way.doubted and not way.counts:
                    add({**NOTHING, "things": {OTHER._replace(names=self.names_of(way.to[1]), others=self.told([("perhaps", node[2])]))}}, True, False, builtin=True)
                elif way.to[0] == "itself":
                    # The name by its own statements: what they define, and a value that another of them gives it.
                    ours = ({"ours": ways.defined, "others": here if ways.value else frozenset()} if ways.defined and way.counts and not way.doubted else
                            {"others": here if its_own else self.told([("named", way.to[1][0])])} if way.to[1] else {})
                    add({**NOTHING, "things": {OTHER._replace(names=self.names_of(way.to[1]), starred=of_a_star, **ours)}}, way.doubted, way.counts)
                else:
                    add(self.of_way(way, get), way.doubted, way.counts, by)
            # What a module defines, and gives by no other statement, is said by no way.
            said = self.told(("named", name) for name in ways.starred) or here
            is_alone = ways.defined and ways.parted is None and not any(way.counts for way in ways.ways)
            alone = {"ours": ways.defined, "others": here if ways.value else frozenset()} if is_alone else {"others": said}
            out["things"] |= {OTHER._replace(by=by, **alone)} if ways.rest else set()
            out["gaps"] |= set(ways.gaps)
            out["value"] = out["value"] or ways.value
            out["defined"] |= ways.defined
        return {"things": up_to(MOST_KEPT, out["things"]), "gaps": frozenset(out["gaps"]), "defined": frozenset(out["defined"]), "value": out["value"]}

    def of_way(self, way: Way, get) -> dict:
        kind, to = way.to
        if kind == "dotted":
            return get(("dotted", to))
        first, rest = self.read_of(to)
        held = get(first)
        for part in rest:
            held = self.taken(held, part, get)
        return held

    def read_of(self, to: tuple) -> tuple:
        path, own, at = to
        read = self.project.read_at_path(path)["references"][at]
        return self.node(read, path, own, False), tuple(read["parts"][1:])

    def taken(self, held: dict, part: str, get) -> dict:
        """What is taken of what a name means: of a module what it has by the name, and of another its name with the part."""
        things, gaps, defined, value = set(), set(), set(), False
        after = lambda names: self.names_of(f"{name}.{part}" for name in names)  # noqa: E731
        for thing in held["things"]:
            if thing.module is None:
                ours = frozenset((path, f"{name}.{part}") for path, name in thing.ours if self.defines(path, f"{name}.{part}"))
                others = {taken_of(other, part) for other in thing.others}
                others |= {("of", path, f"{name}.{part}", "") for path, name in thing.ours if (path, f"{name}.{part}") not in ours}
                things.add(thing._replace(names=after(thing.names), by=after(thing.by), ours=ours, others=self.told(others)))
                continue
            within = get(("dotted", f"{thing.module}.{part}"))
            things |= {each._replace(doubted=each.doubted or thing.doubted, counts=each.counts and thing.counts, builtin=each.builtin and thing.counts, by=each.by | after(thing.by))
                       for each in within["things"]}
            gaps, defined, value = gaps | within["gaps"], defined | within["defined"], value or within["value"]
        gaps |= {gap._replace(parts=gap.parts | {part}, last=part) for gap in held["gaps"] if not gap.of_a_module}
        for path, name in held["defined"]:
            if self.defines(path, f"{name}.{part}"):
                defined.add((path, f"{name}.{part}"))
        return {"things": up_to(MOST_KEPT, things), "gaps": frozenset(gaps), "defined": frozenset(defined), "value": value}

    def defines(self, path: str, qualname: str) -> bool:
        return any(each["qualname"] == qualname for each in self.project.read_at_path(path)["defs"])

    def of_read(self, read: dict, path: str, own, as_written=False) -> dict:
        held = self.solve(self.node(read, path, own, as_written))
        for part in read["parts"][1:]:
            held = self.taken(held, part, self.solve)
        return held

    def module(self, read: dict, parts: list, path: str, own):
        """The one module that the first of a read's parts are (`pkg` of `pkg.__dict__`), by what imports give it and never by how it is
        written; nothing where it may be another module, a value, a definition, or what is not known."""
        held, another = self.solve(self.node(read, path, own, False)), False
        for part in [*parts[1:], None]:
            modules = {thing.module for thing in held["things"] if thing.module}
            # A name of the module's own beside what else it is given says nothing; what an import of it overrules may be it.
            another = another or held["value"] or bool(held["defined"]) or any(thing.module is None and (thing.counts or thing.doubted) for thing in held["things"])
            # A package that gives the name of its module a value or a definition of its own too (`app = make()` beside `app.py`).
            another = another or any(self.hides(module) for module in modules)
            if part is not None:
                held = self.taken(held, part, self.solve)
        sure = {thing.module for thing in held["things"] if thing.module and not thing.doubted}
        return min(sure) if not another and not held["gaps"] and len(modules) == 1 and sure else None

    def hides(self, module: str) -> bool:
        lies, at = self.lies(module)
        ways = self.ways(at) if at and lies == "module" else None
        return bool(ways and (ways.value or ways.defined))

    # The verdict.

    def said(self, things, sure, doubted) -> tuple:
        """Whether some things are one of some names for certain, and may be: the names of it that are certain, whether one is
        doubted, and whether it may be another."""
        things = [thing for thing in things if not any(plain(name) in sure for name in thing.by)]
        is_ = lambda thing, names: any(plain(name) in names for name in thing.names)  # noqa: E731
        certain_ = {plain(name) for thing in things if not thing.doubted for name in thing.names if plain(name) in sure}
        may = any(is_(thing, doubted) or thing.doubted and is_(thing, sure) for thing in things)
        return certain_, may, any(thing.counts and not is_(thing, sure) and not is_(thing, doubted) for thing in things)

    def it_or_ours(self, things, sure, doubted) -> tuple:
        """Whether some things may be one of some names; the classes and functions of the project's that they may be; what else they
        may be; whether they may be what no way of theirs tells; and whether nothing says more than that they may be one."""
        named = lambda thing: any(plain(name) in sure or plain(name) in doubted for name in thing.names)  # noqa: E731
        things = [thing for thing in things if not thing.starred and not any(plain(name) in sure for name in thing.by)]
        others = [thing for thing in things if (thing.counts or thing.builtin) and not named(thing)]
        certain_, may, _ = self.said(things, sure, doubted)
        # One that may be asked for is told as what it is.
        perhaps = [thing for thing in things if thing.counts and named(thing) and not any(plain(name) in sure for name in thing.names)]
        ours = frozenset().union(*(thing.ours for thing in (*others, *perhaps)))
        told = frozenset().union(*(thing.others for thing in up_to(TOLD, others)))
        untold = any(thing.module or not (thing.ours or thing.others) for thing in others) or not (certain_ or ours or may)
        return bool(certain_) or may, ours, told, untold, may and not certain_ and not ours

    # Why it is not known.

    def why(self, read: dict, path: str, own, as_written: bool, ours=False):
        """The first by its words of the reasons that a read may be what is asked for and may be another: that of each way that
        is doubted, of each name whose ways part, and of each name asked for that may be another. `ours`: and of each that is one of
        several of the project's own classes."""
        start = self.node(read, path, own, as_written), tuple(read["parts"][1:])
        return self.why_of(start, self.everything(), ours)

    def is_open(self, node: tuple, rest: tuple, wanted: frozenset, ours: bool) -> bool:
        return self.wanted(node, rest, wanted)[0] or ours and len(frozenset().union(*(thing.ours for thing in self.things_at(node, rest) if thing.counts))) > 1

    def why_of(self, start: tuple, wanted: frozenset, ours=False):
        """The first reason that a name with what is taken of it may be one of the names `wanted`, and may be another."""
        out, met, todo = set(), set(), [(start, wanted)]
        while todo:
            at = todo.pop()
            if at not in met:
                met.add(at)
                todo += self.why_here(*at[0], at[1], out, ours)
        return min(out, default=None)

    def things_at(self, node: tuple, rest: tuple) -> frozenset:
        held = self.solve(node)
        for part in rest:
            held = self.taken(held, part, self.solve)
        return held["things"]

    def wanted(self, node: tuple, rest: tuple, wanted: frozenset) -> tuple:
        """Whether a node may be one of the names `wanted`, each with the name asked for that it is left of or none for a module,
        and may be another."""
        sure = {plain(name) for name, of in wanted if of not in self.asked.doubted} | (set(self.asked.sure) if self.asked.whole else set())
        doubted = ({plain(name) for name, of in wanted if of in self.asked.doubted} | (set(self.asked.doubted) if self.asked.whole else set())) - sure
        # A module is wanted by any name of its file.
        modules = {name for name, of in wanted if of is None}
        things = [thing._replace(names=thing.names | modules & self.project.spelled(thing.module, self.reading)) if modules and thing.module else thing
                  for thing in self.things_at(node, rest)]
        certain_, may, other = self.said(things, sure, doubted)
        return bool(certain_) or may, other

    def everything(self) -> frozenset:
        return frozenset((form, name) for name in (*self.asked.sure, *self.asked.doubted) for form in (name, *([] if "." in name else [f"builtins.{name}"])))

    def without(self, wanted: frozenset, part: str) -> frozenset:
        every = wanted | self.everything() if self.asked.whole else wanted
        return frozenset((name[:-len(part) - 1], of) for name, of in every if name.endswith(f".{part}"))

    def doubts(self, names, wanted: frozenset) -> set:
        """Why a name asked for that one of `names` is may be another."""
        forms = {plain(name) for name in names}
        out = {self.asked.doubted[of] for name, of in wanted if plain(name) in forms and of in self.asked.doubted}
        begins = {plain(begin) for name in names for begin in beginnings(name)} if self.asked.whole else set()
        return out | {self.asked.doubted[begin] for begin in begins if begin in self.asked.doubted}

    def why_here(self, node: tuple, rest: tuple, wanted: frozenset, out: set, ours: bool) -> list:
        """Takes in what a name itself says of why it is not known, and answers what else says it."""
        _, other = self.wanted(node, rest, wanted)
        if not self.is_open(node, rest, wanted, ours):
            return []
        if rest:
            before, part = (node, rest[:-1]), rest[-1]
            modules = {thing.module for thing in self.things_at(*before) if thing.module}
            modules = {module for module in modules if self.is_open(("dotted", f"{module}.{part}"), (), wanted, ours)}
            return [*(((("dotted", f"{module}.{part}"), ()), wanted) for module in modules),
                    *([(before, frozenset((module, None) for module in modules))] if modules else []), (before, self.without(wanted, part))]
        is_one = lambda names: bool({plain(name) for name in names} & ({plain(name) for name, _ in wanted})  # noqa: E731
                                    or self.asked.whole and any(self.asked.is_one(begin) for name in names for begin in beginnings(name)))
        if node[0] == "dotted":
            spelled = self.project.spelled(node[1], self.reading)
            out |= self.doubts(spelled, wanted)
            lies, at = self.lies(node[1])
            if lies == "module":
                (besides, _), (package, _, last) = self.besides(at, node[1]), node[1].rpartition(".")
                out |= {f"`{package}` binds `{last}` to something else than its module `{node[1]}`"} if besides and is_one([node[1]]) else set()
                at = (at, ()) if at and (besides or self.ways(at).gaps) else None
            return [(at, wanted)] if at and lies != "elsewhere" else []
        ways, on = self.ways(node), []
        for way in ways.ways:
            if way.to[0] == "itself":
                asked, another = is_one(way.to[1]), not is_one(way.to[1])
                out |= self.doubts(way.to[1], wanted) if asked else set()
            else:
                to = (way.to, ()) if way.to[0] == "dotted" else self.read_of(way.to[1])
                asked, another = self.wanted(*to, wanted)
                on += [(to, wanted)] if self.is_open(*to, wanted, ours) else []
            out |= {way.why} - {None} if asked or way.counts and another else set()
        out |= {ways.parted} - {None} if other else set()
        return on

    # What the project takes a name from.

    def given(self, name: str) -> tuple:
        """Each name of the project's that a name a rule writes is too, for the project's modules give it what it is: for
        certain, or perhaps, with why."""
        sure, doubted, met = {name}, {}, set()
        todo, perhaps = [(("dotted", name), ())], set()
        while todo or perhaps:
            why, (node, rest) = (None, todo.pop()) if todo else min(perhaps)
            perhaps -= {(why, (node, rest))}
            if (node, rest) in met:
                continue
            met.add((node, rest))
            if len(rest) > LONGEST:
                raise SystemExit(f"a name asked for, {name}, is taken from one of more than {LONGEST} parts, which the evaluator does not look at")
            for to, because in self.given_by(node, rest):
                because = why or because and f"the rule asks for `{name}`, and {because}"
                todo += [] if because else [to]
                perhaps |= {(because, to)} if because else set()
            if node[0] in ("dotted", "itself"):
                names = self.project.spelled(node[1], self.reading) if node[0] == "dotted" else [name.replace(UNNAMED, ".") for name in node[1]]
                # What it is called in its own module alone (`run` of `app.run`) is nobody else's.
                names = filter(self.project.is_ours(self.reading), names) if node[0] == "itself" else names
                for each in (".".join([name, *rest]) for name in names):
                    if why is None:
                        sure.add(each)
                    else:
                        doubted[each] = min(why, doubted.get(each, why))
        return sure, doubted

    def given_by(self, node: tuple, rest: tuple) -> list:
        """What gives a node what it is in the project's own modules, each with why it may be another; `rest`: what is taken
        of it, that none of them says."""
        if node[0] == "itself":
            return []
        if node[0] == "dotted":
            lies, at = self.lies(node[1])
            if lies == "module":
                return [((at, rest), None)] if self.besides(at, node[1])[0] else []
            return self.of_part(*at, rest) if lies == "in" else []
        ways = self.ways(node)
        out, several = [], certain(ways) > 1
        for way in ways.ways:
            why = way.why or (ways.parted if several and way.counts and not way.doubted else None)
            if way.to[0] == "read":
                out += [(to, why or because) for to, because in self.of_part(*self.read_of(way.to[1]), rest)]
            elif any(map(self.project.is_ours(self.reading), [way.to[1]] if way.to[0] == "dotted" else way.to[1])):
                out.append(((way.to, rest), why))
        return out

    def of_part(self, node: tuple, parts: tuple, rest: tuple) -> list:
        """A name with what is taken of it: where it may be modules, what they have by the next part."""
        out = [((node, (*parts, *rest)), None)]
        if parts:
            things = self.things_at(node, parts[:-1])
            another = len({thing.module for thing in things if thing.counts or thing.module}) > 1
            for thing in things:
                name = f"{thing.module}.{parts[-1]}"
                if thing.module and self.project.is_ours(self.reading)(name):
                    why = self.why_of((node, parts[:-1]), frozenset([(thing.module, None)])) or MORE if another or thing.doubted else None
                    out.append(((("dotted", name), rest), why))
        return out
