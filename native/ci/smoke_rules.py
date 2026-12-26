"""The rule file a platform's smoke check judges (plan 0686, task 67): eess-py as installed from the build's
files, alone in a clean venv, reads this folder and judges one rule about it. From the repository's root:
`eess check native/ci/smoke_rules.py`."""

from eess_py import modules, modules_named, project, stdlib

RULES = [
    modules(project("native/ci"))
    .should().only_import(stdlib(), modules_named("eess_binding", "eess_py"))
    .rule(
        id="ci/a-clean-runner-runs-them",
        because="these scripts run on a clean runner, in a venv that holds what was built and nothing else",
        suggestion="write it with the standard library",
    ),
]
