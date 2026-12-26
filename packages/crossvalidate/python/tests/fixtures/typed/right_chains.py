"""What eess-crossvalidate's functions take and give, in types (plan 0686, task 87): `tests/test_crossvalidate_types.py` holds mypy
`--strict` to no error here, and each `assert_type` fails it where a function gives another type."""

from __future__ import annotations

from typing import assert_type

from eess_crossvalidate import Corpus, ExtractedCitation, FeatureSet, Receipt, scenario_citations_resolve
from eess_gherkin import features
from eess_md import corpus

c = corpus(roots=["docs/**"])
f = features(roots=["specs/**"])
assert_type(c, Corpus)
assert_type(f, FeatureSet)
assert_type(scenario_citations_resolve(c, f), Receipt)
assert_type(scenario_citations_resolve(c, f, dir="docs/stories/**", report="return", expect_empty=False, format="json", reason="they are cited"), Receipt)


def cited(text: str) -> list[ExtractedCitation]:
    return []


assert_type(scenario_citations_resolve(c, f, extract=cited), Receipt)
