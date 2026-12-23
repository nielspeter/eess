"""eess: architecture rules judged by eess's native engine. This is its kernel's Python half (plan 0686, task 82), what
`@nielspeter/eess` is in TypeScript: what every dialect's rules raise, warn and return. A rule file asks its dialect
(`from eess_py import …`), which re-exports what it needs of this, and installs it; a dialect is built on `eess.internal`."""

from eess._versions import fits as _fits

_fits("eess", on="eess-binding")

from eess._refusals import ArchConfigError as ArchConfigError
from eess._refusals import ArchRuleError as ArchRuleError
from eess._refusals import EngineFault as EngineFault
from eess._refusals import Finding as Finding
from eess._refusals import Receipt as Receipt
from eess._refusals import Refused as Refused
from eess._runtime import ArchWarning as ArchWarning
from eess._runtime import Pattern as Pattern
from eess._runtime import Terminals as Rule
from eess._runtime import pattern as pattern
from eess._runtime import rules_of as rules_of
from eess._runtime import rules_test as rules_test

__all__ = [
    "ArchConfigError",
    "ArchRuleError",
    "ArchWarning",
    "EngineFault",
    "Finding",
    "Pattern",
    "Receipt",
    "Refused",
    "Rule",
    "pattern",
    "rules_of",
    "rules_test",
]

# Where an author finds them, and so what a traceback and pytest's summary call them: not the file they are written in.
for _public in (ArchConfigError, ArchRuleError, EngineFault, Refused, ArchWarning):
    _public.__module__ = __name__
