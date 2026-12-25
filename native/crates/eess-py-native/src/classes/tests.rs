//! What the source of a class says of a name under it (bug 0898), each shape in a module of its own.
use super::{OfAnObject, Under, under_a_class};
use crate::modules::Modules;
use crate::names::tests::over;

const METHOD: Option<Under> = Some(Under::OfAnObject(OfAnObject::Method));
const PROPERTY: Option<Under> = Some(Under::OfAnObject(OfAnObject::Property));
const ATTRIBUTE: Option<Under> = Some(Under::OfAnObject(OfAnObject::Attribute));
const NOTHING: Option<Under> = Some(Under::Nothing);
/// Called through the class, or not said.
const UNTOLD: Option<Under> = None;

/// Asks of `m.<name>` in a project of `m.py` and `files`.
fn says(name: &str, m: &str, files: &[(&str, &str)], asked: &[(&str, Option<Under>)]) {
    let mut all = vec![("m.py", m)];
    all.extend(files);
    over(name, &all, |_, _, modules: &Modules<'_>| {
        let found = modules.find_named("m");
        for (inside, expected) in asked {
            assert_eq!(
                under_a_class("m", &found, inside, modules),
                *expected,
                "{name}: m.{inside}"
            );
        }
    });
}

#[test]
fn what_an_object_has_is_told_from_what_the_class_has() {
    let m = "from abc import abstractmethod\nfrom functools import cached_property, lru_cache\nfrom other import mark, view\n\
        class A:\n    __slots__ = ('slot',)\n    noted: int\n    shared: ClassVar[int]\n    default = 1\n    field: int = 1\n    \
        def __init__(self): self.set = 1; self.default = 2\n    \
        def method(self): ...\n    async def waits(self, /): ...\n    \
        @lru_cache(None)\n    def kept(self): ...\n    @abstractmethod\n    def abstract(self): ...\n    \
        @property\n    def size(self): ...\n    @size.setter\n    def size(self, to): ...\n    \
        @cached_property\n    def length(self): ...\n    \
        @classmethod\n    def make(cls): ...\n    @staticmethod\n    def plain(self): ...\n    \
        @view\n    def viewed(self): ...\n    @mark\n    @property\n    def marked(self): ...\n    \
        def analyse(text): ...\n    def named(*self): ...\n    def alone(*, self): ...\n    \
        renamed = method\n    class Inner:\n        def method(self): ...\n    \
        if True:\n        def twice(self): ...\n    else:\n        twice = None\n    \
        from other import given\n    for each in (): ...\n\
        def function(): ...\n";
    says(
        "own",
        m,
        &[],
        &[
            ("A.method", METHOD),
            ("A.waits", METHOD),
            ("A.kept", METHOD),
            ("A.abstract", METHOD),
            ("A.size", PROPERTY),
            ("A.length", PROPERTY),
            ("A.slot", ATTRIBUTE),
            ("A.set", ATTRIBUTE),
            ("A.noted", ATTRIBUTE),
            ("A.Inner.method", METHOD),
            ("A.nothing", NOTHING),
            ("A.Inner.nothing", UNTOLD),
            // Under a method, which is no class.
            ("A.kept.cache_clear", UNTOLD),
            // Through the class.
            ("A.make", UNTOLD),
            ("A.plain", UNTOLD),
            ("A.Inner", UNTOLD),
            ("A.default", UNTOLD),
            ("A.field", UNTOLD),
            ("A.shared", UNTOLD),
            ("A.__init__", UNTOLD),
            ("A.__nothing__", UNTOLD),
            ("A.mro", UNTOLD),
            // Not said.
            ("A.viewed", UNTOLD),
            ("A.marked", UNTOLD),
            ("A.analyse", UNTOLD),
            ("A.named", UNTOLD),
            ("A.alone", UNTOLD),
            ("A.renamed", UNTOLD),
            ("A.twice", UNTOLD),
            ("A.given", UNTOLD),
            ("A.each", UNTOLD),
            // No class.
            ("A", UNTOLD),
            ("function.method", UNTOLD),
            ("B.method", UNTOLD),
        ],
    );
}

#[test]
fn a_name_of_a_base_is_the_class_s() {
    let base = "from typing import Generic\nclass Base(Generic[T]):\n    value = 1\n    def close(self): ...\n    def both(self): ...\n    \
        @classmethod\n    def make(cls): ...\n\
        class Outer:\n    class Inner:\n        def close(self): ...\n";
    let m = "import base\nimport base as b\nimport gone\nfrom base import Base as Taken, Base, Outer\nfrom abc import ABC, ABCMeta\n\
        class A(Base):\n    def __init__(self): self.value = 2\n    def make(self): ...\n\
        class Dotted(base.Base): ...\nclass As(b.Base): ...\nclass Of(Taken[int]): ...\n\
        class Two(Unknown, Base): ...\nclass Gone(gone.Base): ...\n\
        class Mixed(A, ABC, object): ...\nclass Meta(Base, metaclass=ABCMeta): ...\nclass Taken(Taken): ...\n\
        class Nested(Outer.Inner): ...\n";
    says(
        "bases",
        m,
        &[("base.py", base)],
        &[
            ("A.close", METHOD),
            ("Dotted.close", METHOD),
            ("As.close", METHOD),
            ("Of.close", METHOD),
            ("Mixed.close", METHOD),
            ("Meta.close", METHOD),
            ("Nested.close", METHOD),
            // The class's own says it, whatever its base does.
            ("A.make", METHOD),
            ("Mixed.make", METHOD),
            ("Dotted.make", UNTOLD),
            // An object's own value hides the class's, which is read through the class.
            ("A.value", UNTOLD),
            ("A.nothing", NOTHING),
            ("Of.nothing", NOTHING),
            ("Mixed.nothing", NOTHING),
            ("Meta.nothing", NOTHING),
            // Both the class and what it hides are the name.
            ("Taken.close", METHOD),
            ("Taken.nothing", NOTHING),
            ("Two.close", UNTOLD),
            ("Gone.close", UNTOLD),
            ("Gone.nothing", UNTOLD),
        ],
    );
}

#[test]
fn a_class_taken_from_elsewhere_is_read_there() {
    let files = [
        (
            "pack/__init__.py",
            "from .one import A\nfrom .star import *\n",
        ),
        ("pack/one.py", "from . import star\nclass A(star.B): ...\n"),
        ("pack/star.py", "class B:\n    def close(self): ...\n"),
        (
            "two.py",
            "class C:\n    @classmethod\n    def close(cls): ...\n",
        ),
        ("served.py", "def __getattr__(name): ...\n"),
        ("many.py", "from listed import *\nfrom pack import *\n"),
        ("listed.py", "__all__ = ['X']\ndef __getattr__(name): ...\n"),
        ("part.py", "from serves import *\nfrom pack import *\n"),
        (
            "serves.py",
            "__all__ = ['X'] + names\ndef __getattr__(name): ...\n",
        ),
        ("some.py", "from adds import *\nfrom pack import *\n"),
        ("adds.py", "__all__ = ['X'] + names\nglobals()['X'] = 1\n"),
        ("system.py", "from nt import *\nfrom pack import *\n"),
        ("round.py", "from about import R\n"),
        ("about.py", "from round import R\n"),
    ];
    let m = "from pack import A, B\nfrom served import S\nfrom two import C\nfrom many import B as Many\nfrom some import B as Some\nfrom part import B as Part\nfrom system import B as Os\nfrom round import R\nclass Here: ...\nHere = B\n\
        class Again:\n    def close(self): ...\nAgain = C\n\
        try:\n    from pack import B as Either\nexcept ImportError:\n    from two import C as Either\n\
        try:\n    from pack import B as Same\nexcept ImportError:\n    from pack.one import A as Same\n\
        try:\n    from pack import B as Twice\nexcept ImportError:\n    from pack.star import B as Twice\n";
    says(
        "taken",
        m,
        &files,
        &[
            ("A.close", METHOD),
            ("B.close", METHOD),
            ("Same.close", METHOD),
            ("Same.nothing", NOTHING),
            // One class by two ways, and a name that two modules take from each other.
            ("Twice.close", METHOD),
            ("Twice.nothing", NOTHING),
            ("R.close", UNTOLD),
            ("Many.close", METHOD),
            // Another module that it takes all of binds no such name by what it writes: what its `globals()` may give is not read.
            ("Some.close", METHOD),
            // Another that serves names by a `__getattr__`, and whose list is put together, may give it that name.
            ("Part.close", UNTOLD),
            ("C.close", UNTOLD),
            // One of the two is called through the class.
            ("Either.close", UNTOLD),
            ("Here.close", UNTOLD),
            ("Again.close", UNTOLD),
            // Python has `nt` on another platform alone.
            ("Os.close", METHOD),
            ("S.close", UNTOLD),
        ],
    );
}

#[test]
fn a_class_that_may_be_given_more_names_has_none_it_lacks() {
    let of = |class: &str, after: &str| {
        format!("import helper\nfrom dataclasses import dataclass\n{class}\n{after}\n")
    };
    let plain = "class A:\n    def __init__(self): self.x = 1";
    let method = |body: &str| {
        format!(
            "class A:\n    def go(self, other): {body}\n    @classmethod\n    def make(cls): {body}\n"
        )
    };
    let told = [
        of(
            plain,
            "a = A()\nisinstance(a, A)\na.nothing = 1\nA.x\n\ndef f(a: A) -> A:\n    if type(a) is A: raise A\n",
        ),
        of("@dataclass\nclass A: ...", "setattr(helper, 'x', 1)\n"),
        of(
            &method(
                "return hash((type(self), 1)), '%s' % (type(self), 1), '{}'.format(type(self)), getattr(type(self), 'x')",
            ),
            "",
        ),
        of(
            &method(
                "return type(other), self.__class__.__name__, type(self)(), super(A, self), setattr(other, 'x', 1)",
            ),
            "",
        ),
        of(
            plain,
            "class B:\n    def f(self): self.nothing = 1; self.__dict__.update({})\n    @classmethod\n    def g(cls): helper.f(cls)\n",
        ),
        of("class A:\n    __slots__ = ['x', 'y']", ""),
        // What an `except` names is asked of what was raised, as by `isinstance`.
        of(
            plain,
            "try: A()\nexcept A: ...\nexcept (A, ValueError) as error: raise error\n",
        ),
        of(plain, "print(1, file=A)\n"),
    ];
    let untold = [
        of(plain, "helper.fill(A)\n"),
        of(plain, "ALL = [A]\n"),
        of(plain, "try: ...\nexcept ValueError: helper.fill(A)\n"),
        of(plain, "print(1, file=helper.fill(A))\n"),
        of(plain, "type('B', (A,), {})\n"),
        of(plain, "A.nothing = 1\n"),
        of(plain, "type(A()).nothing = 1\n"),
        of(plain, "@helper.fill(A)\nclass B: ...\n"),
        of("@helper.fill\nclass A: ...", ""),
        of("class A(metaclass=helper.Meta): ...", ""),
        of("class A:\n    def __getattr__(self, name): ...", ""),
        of("class A:\n    def __init_subclass__(cls): ...", ""),
        of("class A:\n    __slots__ = helper.SLOTS", ""),
        of(&method("setattr(self, other, 1)"), ""),
        of(&method("self.__dict__.update(other)"), ""),
        of(&method("object.__setattr__(self, other, 1)"), ""),
        of(&method("exec(other)"), ""),
        of(&method("helper.fill(type(self))"), ""),
        of(&method("getattr(helper.fill(type(self)), 'x')"), ""),
        of(&method("helper.getattr(type(self))"), ""),
        of(
            "class A:\n    @classmethod\n    def make(cls): return cls",
            "",
        ),
        of("class A:\n    def go(self): return __class__", ""),
    ];
    for (at, m) in told.iter().enumerate() {
        says(&format!("told-{at}"), m, &[], &[("A.nothing", NOTHING)]);
    }
    for (at, m) in untold.iter().enumerate() {
        says(&format!("untold-{at}"), m, &[], &[("A.nothing", UNTOLD)]);
    }
    // An annotation alone announces what something gives: an object's methods, or what makes the class (`email: Mapped[str]`).
    for (at, (class, expected)) in [
        ("@dataclass\nclass A:\n    x: int", ATTRIBUTE),
        (
            "class A:\n    x: int\n    def __getattr__(self, name): ...",
            ATTRIBUTE,
        ),
        ("@helper.define\nclass A:\n    x: int", UNTOLD),
        ("class A(metaclass=helper.Meta):\n    x: int", UNTOLD),
        (
            "class Base:\n    def __init_subclass__(cls): ...\nclass A(Base):\n    x: int",
            UNTOLD,
        ),
        (
            "class Base:\n    x: int\n@helper.define\nclass A(Base): ...",
            UNTOLD,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        says(
            &format!("announced-{at}"),
            &of(class, ""),
            &[],
            &[("A.x", expected)],
        );
    }
    // What another name is given is the class's only where the class goes by another.
    let handed = "class A:\n    def __init__(self): self.x = 1\nB = A\nB.x = 2\n";
    says("handed", handed, &[], &[("A.x", UNTOLD)]);
    let handed = "class Base:\n    def go(self): ...\nclass A(Base): ...\nB = A\nB.go = 1\nother.go = 2\nclass C(Base): ...\n";
    let expected = [("A.go", UNTOLD), ("C.go", METHOD)];
    says("handed-a-base-s", handed, &[], &expected);
}
