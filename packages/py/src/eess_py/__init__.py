"""eess-py: rules about Python code, written in Python and judged by eess's native engine
(plan 0686). In the making: this package holds what only the interpreter knows, read for a rule's
request (`eess_py._environment`, ADR-026 clause 1), and the project's source roots, each with its
reason, run by run of pytest (`eess_py._roots`, clause 2); the builder (`project()`, the subjects, `that()`,
`should()`, …) is generated from eess-py's description (task 81) and the terminals and the command
line follow (tasks 56 and 57). Nothing of it is public API yet."""

__all__: list[str] = []
