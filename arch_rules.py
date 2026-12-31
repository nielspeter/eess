"""Architecture rules over this repository's Python, written in Python and judged by eess-py: what `arch.rules.ts`
is for its TypeScript. From the repository's root, where eess-py is installed: `eess check arch_rules.py`."""

from eess_py import classes, files, modules, modules_named, project, stdlib

kernel = project("packages/core/python")
md = project("packages/md/python")
gherkin = project("packages/gherkin/python")
mermaid = project("packages/mermaid/python")
crossvalidate = project("packages/crossvalidate/python")
p = project("packages/py")

RULES = [
    modules(kernel).that().reside_in("src/eess/**")
    .should().only_import(stdlib(), modules_named("eess_binding"), files("src/eess/**"))
    .rule(
        id="py/the-kernel-knows-no-dialect",
        because="each dialect stands on eess and none on another, so a project that writes one dialect's rules installs one (plan 0089)",
        suggestion="give the runtime what it needs through the dialect's hook (`eess.internal.Dialect`)",
    ),
    modules(md).that().reside_in("src/eess_md/**")
    .should().only_import(stdlib(), modules_named("eess", "eess_binding"), files("src/eess_md/**"))
    .rule(
        id="py/eess-md-stands-on-the-kernel-alone",
        because="a project that writes eess-md's rules in Python installs eess-md, and no other dialect (ADR-027, plan 0089)",
        suggestion="write it with the standard library, or give the kernel's runtime what two dialects need (`eess.internal`)",
    ),
    modules(gherkin).that().reside_in("src/eess_gherkin/**")
    .should().only_import(stdlib(), modules_named("eess", "eess_binding"), files("src/eess_gherkin/**"))
    .rule(
        id="py/eess-gherkin-stands-on-the-kernel-alone",
        because="a project that writes eess-gherkin's rules in Python installs eess-gherkin, and no other dialect (ADR-027, plan 0089)",
        suggestion="write it with the standard library, or give the kernel's runtime what two dialects need (`eess.internal`)",
    ),
    modules(mermaid).that().reside_in("src/eess_mermaid/**")
    .should().only_import(stdlib(), modules_named("eess", "eess_binding"), files("src/eess_mermaid/**"))
    .rule(
        id="py/eess-mermaid-stands-on-the-kernel-alone",
        because="a project that writes eess-mermaid's rules in Python installs eess-mermaid, and no other dialect (ADR-027, plan 0089)",
        suggestion="write it with the standard library, or give the kernel's runtime what two dialects need (`eess.internal`)",
    ),
    modules(crossvalidate).that().reside_in("src/eess_crossvalidate/**")
    .should().only_import(
        stdlib(), modules_named("eess", "eess_binding", "eess_md", "eess_gherkin"), files("src/eess_crossvalidate/**"))
    .rule(
        id="py/eess-crossvalidate-stands-on-what-it-binds",
        because="it holds two dialects to each other, so those are installed with it, and nothing else is (ADR-027, plan 0089)",
        suggestion="write it with the standard library, or name the dialect it binds among its dependencies and here",
    ),
    modules(p).that().reside_in("src/eess_py/**")
    .should().only_import(stdlib(), modules_named("eess", "eess_binding"), files("src/eess_py/**"))
    .rule(
        id="py/stdlib-and-the-binding-only",
        because="eess-py is a development dependency of every project it checks: what it needs, each of them installs",
        suggestion="write it with the standard library, or make it a dependency by a decision (plan 0686)",
    ),
    modules(crossvalidate).that().reside_in("src/eess_crossvalidate/**")
    .should().not_import(modules_named("eess_md._runtime", "eess_md._steps", "eess_md._builder"))
    .rule(
        id="py/eess-crossvalidate-reads-eess-md-by-its-doors",
        because="it asks for a range of eess-md with no upper bound, so a private name that a later eess-md renames breaks every installed eess-crossvalidate (bug 1033)",
        suggestion="import it from `eess_md` or from `eess_md.internal`, and add it there if it is not",
    ),
    *(
        # A warning takes no more than its message, for `warnings.warn` makes it from that alone.
        classes(each).that().reside_in("src/**").and_().extend("Exception").should().extend("eess._refusals._Sent", "Warning")
        .rule(
            id="py/an-exception-comes-out-of-a-worker",
            because="Python makes an exception again from its message alone, so one that takes more breaks the pool of processes it was raised in: `multiprocessing.Pool` never answers",
            suggestion="write `_Sent` first among its bases, or a refusal of eess's own that has it (`ArchConfigError`)",
        )
        for each in (kernel, p)
    ),
]
