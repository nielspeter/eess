"""What eess-crossvalidate's functions take and give, in types (plan 0686, task 87): `tests/test_crossvalidate_types.py` holds mypy
`--strict` to no error here, and each `assert_type` fails it where a function gives another type."""

from __future__ import annotations

from typing import assert_type

from eess_crossvalidate import Corpus, ExtractedCitation, FeatureSet, MdDocument, Receipt, pattern, scenario_citations_resolve, table_er_agree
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


def entity(doc: MdDocument) -> str | None:
    # A document is handed whole, as eess-md's record of it (plan 0686, task 120).
    assert_type(doc.rel_path, str)
    assert_type(doc.text, str)
    return doc.sections[0].name if doc.sections else None


assert_type(table_er_agree(c, table={"section": pattern("Properties"), "name": pattern("Name")}, entity=entity), Receipt)
assert_type(table_er_agree(c, table={"section": pattern("Properties"), "name": pattern("Name"), "type": pattern("Type")}, entity=lambda doc: doc.rel_path, docs="docs/**", report="warn"), Receipt)
