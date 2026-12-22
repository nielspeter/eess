"""Names set on what a dotted name gives (bug 0850)."""
import builtins
import contextlib

import pkg
import pkg.inner as inner

pkg.plain = 1
pkg.inner.deep = 2
inner.one = inner.two = 3
pkg.left, (pkg.right, *pkg.rest) = 1, (2, 3)
(pkg).held = 4
pkg.annotated: int = 5
pkg.only_annotated: int
pkg.counted += 1
del pkg.gone

for pkg.each in [1]:
    pass
with contextlib.nullcontext(1) as pkg.entered:
    pass
ALL = [0 for pkg.met in [1]]

setattr(pkg, "by_setattr", 1)
builtins.setattr(pkg.inner, "by_its_module", 1)
setattr(pkg, "in" "parts", 1)
pkg.__dict__["by_dict"] = 1
pkg.inner.__dict__["of_inner"], other = 1, 2
vars(pkg)["by_vars"] = 1
builtins.vars(inner)["by_its_vars"] = 1
pkg.__dict__["counted"] += 1
pkg.__dict__["annotated"]: int
pkg.__dict__["valued"]: int = 1

pkg.__dict__.setdefault("by_default", 1)
vars(pkg).setdefault("by_its_vars_default", 1)
pkg.__dict__.update(updated=1, twice=2)
pkg.inner.__dict__.update({"updated": 1, "half \ud800": 2, 0: 3, **{}, "in" "parts": 4}, named=5, **{})
vars(pkg).update({"updated_its_vars": 1})

# A name that is not written out.
name = "computed"
setattr(pkg, name, 1)
setattr(pkg, f"f_{name}", 1)
setattr(pkg, *["spread", 1])
setattr(pkg, "written", *[1])
setattr(pkg, "half \ud800", 1)
setattr(pkg, "replaced \ufffd", 1)
pkg.__dict__[0] = 1
pkg.__dict__[name] = 1
pkg.__dict__.update(ALL)
pkg.__dict__.update({name: 1})
vars(pkg).update([("updated", 1)], **ALL)
pkg.__dict__.setdefault(name)
pkg.__dict__ |= {"merged": 1}

# In the globals of a function that a name gives, and of what no name does.
contextlib.nullcontext.__globals__["by_globals"] = 1
contextlib.nullcontext.__globals__.update(by_an_update=1)
contextlib.nullcontext.__globals__.setdefault("by_default", 1)
contextlib.nullcontext.__globals__["counted"] += 1
contextlib.nullcontext.__globals__["annotated"]: int
(lambda: 0).__globals__["by_a_lambda"], other = 1, 2
print().__globals__["by_a_call"] = 1
other.f_globals["by_a_frame"] = 1
other.f_locals["by_a_frame"] = 1
print(name.__globals__["read"], other.f_globals.get("got"))

# What sets no name that is read here.
setattr(pkg, "two")
setattr()
setattr(*[pkg, "starred", 1])
setattr(pkg, name="keyword", value=1)
pkg.setattr(pkg, "by_a_method", 1)
pkg.items["not_its_dict"] = 1
pkg.items.update(not_its_dict=1)
pkg.items.setdefault("not_its_dict", 1)
pkg.__dict__.pop(popped=1)
pkg.__dict__.pop("popped")
pkg.__dict__ += {}
pkg.items |= {"merged": 1}
print().vars(pkg)["of_a_method"] = 1
vars()["its_own"] = 1
vars(pkg, 1)["two_given"] = 1
print(pkg)["of_a_call"] = 1
print().of_a_call = 1
[pkg][0].of_an_item = 1
[pkg][0].__dict__["of_an_item"] = 1
"".join([]).of_a_text = 1
setattr(print(), "on_a_call", 1)


def late():
    pkg.in_a_function = 1
    global other
    other.on_a_global = 1


class Held:
    pkg.in_a_class = 1
    lambda: setattr(pkg, "in_a_lambda", 1)

    def method(self):
        self.of_itself = 1
        self.__private = 2


if 0:
    pkg.in_dead_code = 1


def patched(setattr, vars):
    setattr(pkg, "by_a_parameter", 1)
    vars(pkg)["by_a_parameter"] = 1


def by_its_own_import():
    from builtins import setattr as put

    put(pkg, "by_an_alias", 1)
