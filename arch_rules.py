"""Architecture rules over this repository's Python, written in Python and judged by eess-py: what `arch.rules.ts`
is for its TypeScript. From the repository's root, where eess-py is installed: `eess check arch_rules.py`."""

from eess_py import files, modules, modules_named, project, stdlib

p = project("packages/py")

RULES = [
    modules(p).that().reside_in("src/eess_py/**")
    .should().only_import(stdlib(), modules_named("eess_binding"), files("src/eess_py/**"))
    .rule(
        id="py/stdlib-and-the-binding-only",
        because="eess-py is a development dependency of every project it checks: what it needs, each of them installs",
        suggestion="write it with the standard library, or make it a dependency by a decision (plan 0686)",
    ),
]
