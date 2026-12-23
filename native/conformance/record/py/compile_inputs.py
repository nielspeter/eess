"""Writes the inputs of the compile cases (cases/py-parse/compile/inputs/): what CPython parses and refuses when it
compiles the source, each beside its nearest form that runs (plan 0686, task 7; bug 0694). A check of the compiler's
that refuses a program Python runs is worse than one not made, so none is without its pair: `<check>.py` is refused by
one version at least, and `<check>-ok.py` runs on 3.15 and on each version that parses `<check>.py` and does not
compile it (`tests/parse_cases.rs` holds both).

    python3 compile_inputs.py <folder>

Then `parse.py` records CPython's answer for each.
"""

import pathlib
import sys

# A function's parameters, and the type parameters of a function, a class or an alias.
PARAMETERS = {
    "twice": ("def f(a, a): pass\n", "def f(a, b): pass\n"),
    "twice-in-a-lambda": ("lambda a, *a: a\n", "lambda a, *b: a\n"),
    "twice-by-keyword": ("def f(*a, b, a): pass\n", "def f(*a, b, c): pass\n"),
    "twice-mangled": (
        "class C:\n    def f(self, __a, _C__a): pass\n",
        "class C:\n    def f(self, __a, _D__a): pass\n",
    ),
    "twice-in-a-default": ("def f(a, b=lambda c, c: c): pass\n", "def f(a, b=lambda a: a): pass\n"),
    "type-twice": ("def f[T, *T](): pass\n", "def f[T, *Ts](T): pass\n"),
    "type-twice-in-an-alias": ("type A[T, T] = T\n", "type A[T, U] = T\n"),
    "type-reserved": ("class C[__classdict__]: pass\n", "class C[__class__]: pass\n"),
    "type-with-no-default": ("class C[T = int, U]: pass\n", "class C[T = int, U = T]: pass\n"),
    "type-with-no-default-later": ("def f[S, *T = (), **U](): pass\n", "def f[S, *T, **U](): pass\n"),
}

# `global` and `nonlocal`, by what the scope has done with the name before.
DECLARATIONS = {
    "global-of-a-parameter": ("def f(a):\n    global a\n", "def f(b):\n    global a\n"),
    "global-after-a-use": (
        "def f():\n    print(a)\n    global a\n",
        "def f():\n    global a\n    print(a)\n",
    ),
    "global-after-a-use-in-a-scope-inside": (
        "def f():\n    [a for a in b]\n    global b\n",
        "def f():\n    [a for a in b]\n    global a\n",
    ),
    "global-after-a-value": ("def f():\n    a = 1\n    global a\n", "def f():\n    global a\n    a = 1\n"),
    "global-after-a-value-in-a-module": ("a = 1\nglobal a\n", "import a\nglobal a\n"),
    "global-after-an-annotation": ("def f():\n    a: int\n    global a\n", "def f():\n    (a): int\n    global a\n"),
    "global-after-super": (
        "def f():\n    super\n    global __class__\n",
        "class C:\n    super\n    global __class__\n",
    ),
    "global-after-debug": (
        "def f():\n    (__debug__)\n    __debug = 1\n    global __debug\n",
        "def f():\n    (__debug__)\n    global __debug__\n",
    ),
    "global-then-an-annotation": (
        "def f():\n    global a\n    a: int = 1\n",
        "global a\na: int = 1\ndef f():\n    global b\n    (b): int = 1\n",
    ),
    "nonlocal-of-a-parameter": (
        "def f(a):\n    def g(a):\n        nonlocal a\n",
        "def f(a):\n    def g(b):\n        nonlocal a\n",
    ),
    "nonlocal-after-a-use": (
        "def f(a):\n    def g():\n        a()\n        nonlocal a\n",
        "def f(a):\n    def g():\n        nonlocal a\n        a()\n",
    ),
    "nonlocal-after-a-value": (
        "def f(a):\n    def g():\n        for a in b: pass\n        nonlocal a\n",
        "def f(a):\n    def g():\n        nonlocal a\n        for a in b: pass\n",
    ),
    "nonlocal-then-an-annotation": (
        "def f(a):\n    def g():\n        nonlocal a\n        a: int\n",
        "def f(a):\n    def g():\n        nonlocal a\n        (a): int\n",
    ),
    "nonlocal-in-a-module": ("a = 1\ndef f(): pass\nnonlocal b\n", "a = 1\ndef f(): pass\nglobal b\n"),
    "nonlocal-of-no-name": (
        "a = 1\ndef f():\n    def g():\n        nonlocal a\n",
        "a = 1\ndef f():\n    def g():\n        nonlocal a\n    a = 2\n",
    ),
    "nonlocal-of-a-class-name": (
        "class C:\n    a = 1\n    def f(self):\n        nonlocal a\n",
        "class C:\n    a = 1\n    def f(self):\n        nonlocal __class__\n",
    ),
    "nonlocal-of-the-namespace-of-a-class": (
        "class C:\n    nonlocal __classdict__\n",
        "class C:\n    def f(self):\n        nonlocal __classdict__\n",
    ),
    "nonlocal-of-a-global": (
        "def f():\n    global a\n    def g():\n        nonlocal a\n",
        "def f(a):\n    def h():\n        global a\n    def g():\n        nonlocal a\n",
    ),
    "nonlocal-and-global": (
        "def f(a):\n    def g():\n        nonlocal a\n        global a\n",
        "def f(a, b):\n    def g():\n        nonlocal a\n        global b\n",
    ),
    "nonlocal-of-a-type-parameter": (
        "def f[T]():\n    nonlocal T\n",
        "def f[T]():\n    T = 1\n    def g():\n        nonlocal T\n",
    ),
    "nonlocal-second-of-two": (
        "def f(a):\n    def g():\n        nonlocal a, b\n",
        "def f(a, b):\n    def g():\n        nonlocal a, b\n",
    ),
}

# What may not stand in the scopes that the compiler makes for itself.
HIDDEN = {
    "yield-in-a-bound": ("def f[T: (yield)](): pass\n", "def f[T](a=lambda: (yield)): pass\n"),
    "yield-in-a-constraint": ("class C[T: ((yield), a)]: pass\n", "class C[T: (b, a)]: pass\n"),
    "yield-in-a-default": ("def f():\n    class C[T = (yield)]: pass\n", "def f():\n    class C[T = int]: pass\n    yield\n"),
    "yield-in-a-paramspec-default": (
        "def f():\n    type A[**P = (yield)] = 1\n",
        "def f():\n    type A[**P = [int]] = 1\n    yield\n",
    ),
    "yield-in-a-typevartuple-default": (
        "def f():\n    type A[*Ts = (yield)] = 1\n",
        "def f():\n    type A[*Ts = ()] = 1\n    yield\n",
    ),
    "yield-in-an-alias": ("def f():\n    type A = (yield)\n", "def f():\n    A = (yield)\n"),
    "yield-in-an-alias-lambda": (
        "def f():\n    type A = [(yield from a) for a in b]\n",
        "def f():\n    type A = lambda: (yield from a)\n",
    ),
    "yield-in-generic-bases": ("def f():\n    class C[T]((yield)): pass\n", "def f():\n    class C((yield)): pass\n"),
    "yield-in-an-annotation": ("def f():\n    def g(a: (yield)): pass\n", "def f():\n    def g(a=(yield)): pass\n"),
    "yield-in-a-value-annotation": ("def f():\n    a: (yield) = 1\n", "def f():\n    a: int = (yield)\n"),
    "await-in-a-bound": (
        "async def f():\n    def g[T: (await a)](): pass\n",
        "async def f():\n    def g[T](b=await a): pass\n",
    ),
    "await-in-an-annotation": (
        "async def f():\n    def g(a: (await b)): pass\n",
        "async def f():\n    def g(a=await b): pass\n",
    ),
    "named-in-a-bound": ("class C[T: (a := int)]: pass\n", "class C[T: int]: (a := int)\n"),
    "named-in-an-alias": ("type A = (a := int)\n", "type A = lambda: (a := int)\n"),
    "named-in-generic-bases": ("class C[T](a := B): pass\n", "class C(a := B): pass\n"),
    "named-in-an-annotation": ("def f(a: (b := int)): pass\n", "def f(a=(b := int)): pass\n"),
    "named-in-a-future-annotation": (
        "from __future__ import annotations\ndef f() -> (b := int): pass\n",
        "from __future__ import annotations\ndef f(a=(b := int)): pass\n",
    ),
    "comprehension-in-a-class-bound": (
        "class C:\n    def f[T: [a for a in b]](self): pass\n",
        "class C:\n    def f[T: b](self, c=[a for a in b]): pass\n",
    ),
    "comprehension-in-a-class-alias": (
        "class C:\n    type A = {a for a in b}\n",
        "type A = {a for a in b}\nclass C:\n    A = {a for a in b}\n",
    ),
    "generator-in-a-class-alias": ("class C:\n    type A = f(a for a in b)\n", "class C:\n    A = f(a for a in b)\n"),
    "lambda-in-a-class-alias": ("class C:\n    type A = lambda: 1\n", "class C:\n    A = lambda: 1\n"),
    "lambda-in-generic-bases-of-a-class": (
        "class C:\n    class D[T](f(lambda: 1)): pass\n",
        "class C:\n    class D(f(lambda: 1)): pass\n",
    ),
    # Of a generic method, whose annotations are in the class's sight; as strings they are in no scope that 3.12 minds.
    "lambda-in-a-generic-methods-annotation": (
        "class C:\n    def f[T](self, a: Annotated[T, Check(lambda b: b > 0)]) -> T: pass\n",
        "from __future__ import annotations\nclass C:\n    def f[T](self, a: Annotated[T, Check(lambda b: b > 0)]) -> T: pass\n",
    ),
    "lambda-in-a-generic-methods-return": (
        "class C:\n    def f[T](self) -> Annotated[T, Field(default_factory=lambda: 1)]: pass\n",
        "from __future__ import annotations\nclass C:\n    def f[T](self) -> Annotated[T, Field(default_factory=lambda: 1)]: pass\n",
    ),
    "comprehension-in-a-generic-methods-annotation": (
        "class C:\n    def f[T](self, a: Literal[tuple(b for b in c)]): pass\n",
        "from __future__ import annotations\nclass C:\n    def f[T](self, a: Literal[tuple(b for b in c)]): pass\n",
    ),
    "lambda-in-a-generic-methods-bound-in-the-future": (
        "from __future__ import annotations\nclass C:\n    def f[T: Check(lambda: 1)](self, a: T): pass\n",
        "from __future__ import annotations\nclass C:\n    async def f[T](self, *a: Check(lambda: 1), **b: {c: d for c in e}): pass\n",
    ),
}

# `:=` in a comprehension.
NAMED = {
    "of-what-it-goes-through": ("[(a := 1) for a in b]\n", "[(c := 1) for a in b]\n"),
    "of-what-one-around-goes-through": (
        "[[(a := 1) for c in d] for a in b]\n",
        "[[(e := 1) for c in d] for a in b]\n",
    ),
    "before-it-is-gone-through": ("[1 for a in b if (c := a) for c in a]\n", "[1 for a in b if (c := a) for d in a]\n"),
    "in-what-is-gone-through": ("[a for a in (c := b)]\n", "[a for a in b if (c := a)]\n"),
    "in-what-is-gone-through-second": ("[a for d in b for a in (c := d)]\n", "[a for d in b for a in d if (c := d)]\n"),
    "in-a-lambda-gone-through": ("[a for a in (lambda: (c := b))()]\n", "(lambda: [a for a in b if (c := a)])()\n"),
    "in-a-class": ("class C:\n    [(c := a) for a in b]\n", "class C:\n    (c := 1)\n    f = lambda: [(c := a) for a in b]\n"),
    "in-an-alias": ("type A = [(c := a) for a in b]\n", "type A = lambda: [(c := a) for a in b]\n"),
    "in-generic-bases": ("class C[T]([(c := a) for a in b]): pass\n", "class C([(c := a) for a in b]): pass\n"),
    "in-a-bound": ("def f[T: [(c := a) for a in b]](): pass\n", "def f[T](d=[(c := a) for a in b]): pass\n"),
    "of-a-global": (
        "def f():\n    [(c := a) for a in b]\n    global c\n",
        "def f():\n    global c\n    [(c := a) for a in b]\n",
    ),
}

# Where a `return`, a `yield`, an `await`, a `break` or a `continue` belongs.
PLACES = {
    "return-in-a-module": ("if a:\n    return\n", "def f():\n    return\n"),
    "return-in-a-class": ("def f():\n    class C:\n        return 1\n", "def f():\n    class C: pass\n    return 1\n"),
    "return-from-an-async-generator": (
        "async def f():\n    return 1\n    yield\n",
        "async def f():\n    return\n    yield\ndef g():\n    return 1\n    yield\n",
    ),
    "return-from-an-async-generator-later": (
        "async def f():\n    yield\n    if a:\n        return\n    return 1\n    return 2\n",
        "async def f():\n    def g():\n        yield\n    return 1\n    return 2\n",
    ),
    "yield-in-a-module": ("a = yield\n", "a = lambda: (yield)\n"),
    "yield-in-a-class": ("def f():\n    class C:\n        yield 1\n", "def f():\n    class C: pass\n    yield 1\n"),
    "yield-from-in-a-module": ("yield from a\n", "def f(): yield from a\n"),
    "yield-from-in-an-async-function": (
        "async def f():\n    yield from a\n",
        "async def f():\n    yield a\n    def g(): yield from a\n",
    ),
    "yield-in-a-list-comprehension": (
        "def f():\n    [(yield a) for a in b]\n",
        "def f():\n    [a for a in (yield b)]\n",
    ),
    "yield-in-a-set-comprehension": (
        "def f():\n    {a for a in b if (yield)}\n",
        "def f():\n    {(lambda: (yield)) for a in b}\n",
    ),
    "yield-in-a-dict-comprehension": ("def f():\n    {a: (yield) for a in b}\n", "def f():\n    {a: (yield)}\n"),
    "yield-in-a-generator": (
        "def f():\n    g(a for a in b for c in (yield from a))\n",
        "def f():\n    g(a for a in (yield from b))\n",
    ),
    "await-in-a-module": ("a = await b\n", "async def f(): a = await b\n"),
    "await-in-a-class": (
        "async def f():\n    class C:\n        await b\n",
        "async def f():\n    class C: pass\n    await b\n",
    ),
    "await-in-a-function": ("def f():\n    await a\n", "async def f():\n    await a\n"),
    "await-in-a-lambda": ("async def f():\n    lambda: await a\n", "async def f():\n    (lambda: a, await a)\n"),
    "await-in-a-comprehension": ("[await a for a in b]\n", "(await a for a in b)\n"),
    "await-in-a-comprehension-of-a-function": (
        "def f():\n    return [a for a in b if await a]\n",
        "async def f():\n    return [a for a in b if await a]\n",
    ),
    "await-in-a-comprehension-in-another": (
        "def f():\n    return [[await a for a in b] for b in c]\n",
        "def f():\n    return ([await a for a in b] for b in c)\n",
    ),
    "await-in-what-is-gone-through": ("def f():\n    return (a for a in await b)\n", "def f():\n    return (a for c in d for a in await c)\n"),
    "async-for": ("def f():\n    async for a in b: pass\n", "async def f():\n    async for a in b: pass\n"),
    "async-for-in-a-module": ("async for a in b: pass\n", "for a in b: pass\n"),
    "async-with": ("def f():\n    async with a: pass\n", "async def f():\n    async with a: pass\n"),
    "async-comprehension": ("def f():\n    return {a async for a in b}\n", "def f():\n    return (a async for a in b)\n"),
    "async-comprehension-in-a-module": ("a = {a: 1 async for a in b}\n", "async def f():\n    a = {a: 1 async for a in b}\n"),
    "break-in-a-module": ("break\n", "while a: break\n"),
    "break-in-an-else": ("for a in b: pass\nelse: break\n", "for c in d:\n    for a in b: pass\n    else: break\n"),
    "break-in-a-function-in-a-loop": (
        "while a:\n    def f():\n        break\n",
        "while a:\n    def f(): pass\n    break\n",
    ),
    "continue-in-a-class-in-a-loop": (
        "while a:\n    class C:\n        continue\n",
        "while a:\n    class C: pass\n    continue\n",
    ),
    "continue-in-an-if": ("if a:\n    continue\n", "for a in b:\n    if a:\n        continue\n"),
    "continue-in-a-try": (
        "try:\n    pass\nfinally:\n    continue\n",
        "for a in b:\n    try:\n        continue\n    finally:\n        pass\n",
    ),
}

# `import *`, `lazy` and `__future__`.
IMPORTS = {
    "star-in-a-function": ("def f():\n    from a import *\n", "if a:\n    from a import *\n"),
    "star-in-a-class": ("class C:\n    from a import *\n", "class C: pass\nfrom a import *\n"),
    "future-late": (
        "'text'\nimport a\nfrom __future__ import division\n",
        "'text'\nfrom __future__ import division\nimport a\n",
    ),
    "future-after-a-second-text": (
        "'text'\n'text'\nfrom __future__ import division\n",
        "'text'\n# text\nfrom __future__ import (division,\n  annotations); from __future__ import generators\n",
    ),
    "future-in-a-function": (
        "from __future__ import division\ndef f():\n    from __future__ import division\n",
        "from __future__ import division\ndef f():\n    from __future__.a import division\n",
    ),
    "future-unknown": (
        "from __future__ import division, a\n",
        "from __future__ import (nested_scopes, generators, division, absolute_import, with_statement,\n"
        "    print_function, unicode_literals, generator_stop, annotations)\n",
    ),
    "future-braces": ("from __future__ import braces\n", "from __future__ import annotations as braces\n"),
    "future-star": ("from __future__ import *\n", "from a import *\n"),
    "future-of-a-package": ("from .__future__ import a\n", "from . import a\n"),
    "future-late-of-a-package": ("import a\nfrom .__future__ import division\n", "import a\nfrom .a import division\n"),
    "future-lazy": ("lazy from __future__ import division\n", "from __future__ import division\nlazy from a import b\n"),
    "lazy-in-a-function": ("def f():\n    lazy import a\n", "def f():\n    import a\nlazy import a\n"),
    "lazy-in-a-class": ("class C:\n    lazy from a import b\n", "class C:\n    from a import b\nlazy from a import b\n"),
    "lazy-in-a-try": (
        "try:\n    lazy import a\nexcept b:\n    pass\n",
        "try:\n    import a\nexcept b:\n    pass\nlazy import a\n",
    ),
    "lazy-in-a-finally": (
        "try:\n    pass\nfinally:\n    if a:\n        lazy import a\n",
        "try:\n    pass\nfinally:\n    pass\nif a:\n    lazy import a\n",
    ),
    "lazy-star": ("lazy from a import *\n", "lazy from a import (b, c)\n"),
}

# `__debug__`, which is a constant.
DEBUG = {
    "a-value": ("__debug__ = 1\n", "a = __debug__\n"),
    "a-target-in-a-tuple": ("a, [b, *__debug__] = c\n", "a, [b, *c] = __debug__\n"),
    "a-for": ("for __debug__ in a: pass\n", "for a in __debug__: pass\n"),
    "a-with": ("with a as __debug__: pass\n", "with __debug__ as a: pass\n"),
    "an-except": ("try: pass\nexcept a as __debug__: pass\n", "try: pass\nexcept __debug__ as a: pass\n"),
    "an-import": ("import a, b as __debug__\n", "import a, __debug__.b as b\n"),
    "an-import-from": ("from a import (b,\n  c as __debug__)\n", "from a import (b,\n  __debug__ as c)\n"),
    "a-function": ("@a\ndef __debug__(): pass\n", "@__debug__\ndef a(): pass\n"),
    "a-class": ("class __debug__: pass\n", "class a(__debug__): pass\n"),
    "an-alias": ("a; type __debug__ = 1\n", "a; type A = __debug__\n"),
    "a-type-parameter": ("def f[__debug__](): pass\n", "def f[a: __debug__](): pass\n"),
    "a-parameter": ("def f(a, *__debug__): pass\n", "def f(a=__debug__): pass\n"),
    "an-argument": ("f(a, __debug__=1)\n", "f(__debug__, a=__debug__)\n"),
    "a-class-argument": ("class C(__debug__=1): pass\n", "class C(a=__debug__): pass\n"),
    "a-named": ("(__debug__ := 1)\n", "(a := __debug__)\n"),
    "a-comprehension": ("[1 for __debug__ in a]\n", "[__debug__ for a in __debug__]\n"),
    "added-to": ("__debug__ += 1\n", "a += __debug__\n"),
    "annotated": ("__debug__: int\n", "a: __debug__\n"),
    "annotated-in-parentheses": ("(__debug__): int\n", "(a): __debug__\n"),
    "annotated-in-parentheses-with-a-value": ("(__debug__): int = 1\n", "(a): int = __debug__\n"),
    "deleted": ("del a, __debug__\n", "del a[__debug__]\n"),
    "an-attribute": ("a.__debug__ = 1\n", "a.b = a.__debug__\n"),
    "an-attribute-deleted": ("del a.__debug__\n", "del a.__debug__.b\n"),
    "an-attribute-added-to": ("a.__debug__ += 1\n", "a.__debug__.b += 1\n"),
    "a-pattern": ("match a:\n    case [b, __debug__]: pass\n", "match __debug__:\n    case [b]: pass\n"),
    "a-pattern-as": ("match a:\n    case 1 as __debug__: pass\n", "match a:\n    case 1 as b: __debug__\n"),
    "a-pattern-star": ("match a:\n    case [*__debug__]: pass\n", "match a:\n    case [*b] if __debug__: pass\n"),
    "a-pattern-rest": ("match a:\n    case {1: b, **__debug__}: pass\n", "match a:\n    case {1: b, **c}: pass\n"),
    "a-pattern-keyword": ("match a:\n    case b(__debug__=1): pass\n", "match a:\n    case __debug__(b=1): pass\n"),
}

# What one statement or call may hold once, or only last.
ONCE = {
    "keyword-in-a-call": ("f(a=1, b=2, a=3)\n", "f(a=1, b=2, **{'a': 3})\n"),
    "keyword-in-a-call-in-a-call": ("f(a=g(a=1), b=g(b=1, b=1))\n", "f(a=g(a=1), b=g(b=1))\n"),
    # An annotation that is never evaluated has no code.
    "keyword-in-an-annotation": (
        "def f(a: g(b=1, b=2)): pass\n",
        "from __future__ import annotations\ndef f(a: g(b=1, b=2)): pass\n",
    ),
    "keyword-in-an-annotation-of-a-module": ("a: g(b=1, b=2)\n", "def f():\n    a: g(b=1, b=2)\n"),
    "keyword-in-a-class": ("class C(a=1, a=2): pass\n", "class C(a=1, b=2): pass\n"),
    "bare-except": (
        "try: pass\nexcept: pass\nexcept a: pass\n",
        "try: pass\nexcept a: pass\nexcept: pass\nelse: pass\n",
    ),
    "starred-in-a-target": ("*a, *b = c\n", "*a, b = *c, *d\n"),
    "starred-in-a-list-target": ("for a, [*b, *c] in d: pass\n", "for *a, [*b, c] in d: pass\n"),
}

# A `*a` that stands alone.
STARRED = {
    "a-value": ("a = *b\n", "a = *b,\n"),
    "a-statement": ("*a\n", "*a, b\n"),
    "a-target": ("*a = b\n", "*a, = b\n"),
    "a-for-target": ("for *a in b: pass\n", "for [*a] in b: pass\n"),
    "a-returned": ("def f(): return *a\n", "def f(): return *a, b\n"),
    "a-yielded": ("def f(): yield *a\n", "def f(): yield *a, b\n"),
    "in-a-field": ("f'{*a}'\n", "f'{*a,}'\n"),
    "a-for-value": ("for a in *b: pass\n", "for a in *b, c: a[*b] = 1\n"),
    "a-with-target": ("with a as *b: pass\n", "with a as (*b,): pass\n"),
    "of-an-assignment-in-a-call": ("f(*a, *b)[*c] = *d\n", "f(*a, *b)[*c] = *d, [*d], {*d}\n"),
    "before-an-annotation": ("def f(*a: *b) -> list[*c]:\n    *d\n", "def f(*a: *b) -> list[*c]:\n    *d,\n"),
    "after-256": (f"[{'a, ' * 256}*b] = c\n", f"[{'a, ' * 255}*b] = c\n"),
    "after-256-and-twice": (f"{'a, ' * 256}*b, *c = d\n", f"d = {'a, ' * 256}*b, *c\n"),
    "twice-then-after-256": (f"*c, {'a, ' * 256}*b = d\n", f"*c, {'a, ' * 256}b = d\n"),
}

# Patterns.
PATTERNS = {
    "wildcard-not-last": (
        "match a:\n    case _: pass\n    case 1: pass\n",
        "match a:\n    case _ if b: pass\n    case _: pass\n",
    ),
    "name-not-last": (
        "match a:\n    case 1: pass\n    case b: pass\n    case c: pass\n",
        "match a:\n    case [b]: pass\n    case b.c: pass\n    case c: pass\n",
    ),
    "name-in-an-as-not-last": (
        "match a:\n    case (_ as b): pass\n    case 1: pass\n",
        "match a:\n    case (1 as b): pass\n    case 2: pass\n",
    ),
    "wildcard-in-an-or": ("match a:\n    case 1 | _ | 2: pass\n", "match a:\n    case 1 | 2 | _: pass\n"),
    "name-in-an-or": ("match a:\n    case b | 1: pass\n", "match a:\n    case b.c | 1: pass\n"),
    "or-in-an-or": ("match a:\n    case [(1 | b) | b]: pass\n", "match a:\n    case [(1 | 2) | 3]: pass\n"),
    "starred-twice": ("match a:\n    case [*_, 1, *b]: pass\n", "match a:\n    case [[*_], 1, *b]: pass\n"),
    "keyword-twice": (
        "match a:\n    case C(b=1, c=2, b=3): pass\n",
        "match a:\n    case C(b=1, c=C(b=2)): pass\n",
    ),
    "f-string": ("match a:\n    case 1: pass\n    case f'b': pass\n", "match a:\n    case 1: pass\n    case 'b': pass\n"),
    "f-string-after-a-string": ("match a:\n    case ('b'\n          f'{c}'): pass\n", "match a:\n    case ('b'\n          'c'): pass\n"),
    "t-string": ("match a:\n    case t'b': pass\n", "match a:\n    case b if t'b': pass\n"),
    "f-string-as-a-key": ("match a:\n    case {'b' f'c': 2}: pass\n", "match a:\n    case {'b' 'c': 2}: pass\n"),
    "starred-after-256": (f"match a:\n    case [{'_, ' * 256}*b]: pass\n", f"match a:\n    case [{'_, ' * 255}*b]: pass\n"),
    "starred-after-256-and-twice": (
        f"match a:\n    case [{'_, ' * 256}*b, *c]: pass\n",
        f"match a:\n    case [{'_, ' * 256}*_]: pass\n",
    ),
}

# What leaves a loop or a function from a handler of an `except*`.
STAR_HANDLERS = {
    "break": (
        "while a:\n    try: pass\n    except* B: break\n",
        "while a:\n    try: pass\n    except* B:\n        while c: break\n",
    ),
    "continue": (
        "while a:\n    try: pass\n    except* B: continue\n",
        "while a:\n    try: pass\n    except* B: pass\n    else: continue\n    finally: pass\n",
    ),
    "break-with-no-loop": ("try: pass\nexcept* B: break\n", "while a:\n    try: pass\n    except B: break\n"),
    "break-in-an-else": (
        "while a:\n    try: pass\n    except* B:\n        while c: pass\n        else: break\n",
        "while a:\n    try: pass\n    except* B: pass\n    break\n",
    ),
    "return": (
        "def f():\n    try: pass\n    except* B:\n        while c: return\n",
        "def f():\n    try: return\n    except* B: pass\n    return\n",
    ),
    "return-a-value": ("def f():\n    try: pass\n    except* B: return b\n", "def f():\n    try: pass\n    except B: return b\n"),
    "return-a-constant": (
        "def f():\n    try: pass\n    except* B: return 1\n",
        "def f():\n    try: pass\n    except* B:\n        def g(): return 1\n",
    ),
    "return-a-constant-below": ("def f():\n    try: pass\n    except* B: return (\n        1)\n", "def f():\n    try: pass\n    except* B: (\n        1)\n"),
    "return-in-a-handler-inside": (
        "def f():\n    try: pass\n    except* B:\n        try: pass\n        except C: return\n",
        "def f():\n    try: pass\n    except* B:\n        class C:\n            while a: break\n",
    ),
    "return-in-a-module": ("try: pass\nexcept* B: return\n", "try: pass\nexcept* B: lambda: 1\n"),
}

# Of more than one error, the one that CPython names: the grammar's before any other, then a `__future__`'s, the
# symbol table's as it is built, a declaration's, and the code's.
ORDER = {
    "future-before-the-table": (
        "from __future__ import a\ndef f(b, b): pass\n",
        "from __future__ import annotations\ndef f(b, c): pass\n",
    ),
    "grammar-before-the-table": ("def f(b, b): pass\na = )\n", "def f(b, c): pass\na = ()\n"),
    "table-before-the-code": ("return\ndef f(b, b): pass\n", "def f(b, c): return\n"),
    "table-before-a-declaration": (
        "def f():\n    nonlocal a\ndef g(b, b): pass\n",
        "def f(a):\n    def g():\n        nonlocal a\n",
    ),
    "declaration-before-the-code": ("return\ndef f():\n    nonlocal a\n", "def f():\n    global a\n    return\n"),
    "declaration-around-before-one-inside": (
        "def f():\n    def g():\n        nonlocal b\n    nonlocal a\n",
        "def f(a, b):\n    def g():\n        nonlocal b\n        def h():\n            nonlocal a\n",
    ),
    "default-before-a-parameter": (
        "def f(b, b, c=lambda d, d: d): pass\n",
        "def f(b, c=lambda b: b): pass\n",
    ),
    "code-first-in-the-source": ("break\nreturn\n", "while a: break\n"),
    # Whether a function yields is known at its end.
    "return-before-the-code-below-it": (
        "async def f():\n    return 1\n    yield\n    break\n",
        "async def f():\n    return\n    yield\n    while a: break\n",
    ),
}

GROUPS = {
    "parameter": PARAMETERS,
    "declared": DECLARATIONS,
    "hidden": HIDDEN,
    "named": NAMED,
    "place": PLACES,
    "import": IMPORTS,
    "debug": DEBUG,
    "once": ONCE,
    "starred": STARRED,
    "pattern": PATTERNS,
    "star-handler": STAR_HANDLERS,
    "order": ORDER,
}


def main() -> None:
    folder = pathlib.Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    for old in folder.glob("*.py"):
        old.unlink()
    count = 0
    for group, pairs in GROUPS.items():
        for name, (refused, runs) in pairs.items():
            (folder / f"{group}-{name}.py").write_bytes(refused.encode())
            (folder / f"{group}-{name}-ok.py").write_bytes(runs.encode())
            count += 2
    print(f"{count} inputs")


if __name__ == "__main__":
    main()
