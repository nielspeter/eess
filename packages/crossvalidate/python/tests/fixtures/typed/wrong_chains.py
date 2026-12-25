"""Calls that are wrong, each on a line of its own with the error mypy `--strict` must give it (plan 0686, task 87), whole: a call
refused for another reason than its own proves nothing. `tests/test_crossvalidate_types.py` holds the errors of this file to these
comments, none more and none less."""

from __future__ import annotations

from typing import assert_type

from eess_crossvalidate import Corpus, scenario_citations_resolve
from eess_gherkin import features
from eess_md import corpus

c = corpus(roots=["docs/**"])
f = features(roots=["specs/**"])

scenario_citations_resolve(f, f)  # E: Argument 1 to "scenario_citations_resolve" has incompatible type "FeatureSet"; expected "Corpus"  [arg-type]
scenario_citations_resolve(c)  # E: Too few arguments for "scenario_citations_resolve"  [call-arg]
scenario_citations_resolve(c, f, report="throw")  # E: Argument "report" to "scenario_citations_resolve" has incompatible type "Literal['throw']"; expected "Literal['return', 'raise', 'warn']"  [arg-type]
scenario_citations_resolve(c, f, directory="docs/**")  # E: Unexpected keyword argument "directory" for "scenario_citations_resolve"  [call-arg]
assert_type(scenario_citations_resolve(c, f), Corpus)  # E: Expression is of type "Receipt", not "Corpus"  [assert-type]
