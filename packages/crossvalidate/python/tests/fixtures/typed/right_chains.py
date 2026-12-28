"""What eess-crossvalidate's functions take and give, in types (plan 0686, task 87): `tests/test_crossvalidate_types.py` holds mypy
`--strict` to no error here, and each `assert_type` fails it where a function gives another type."""

from __future__ import annotations

from typing import assert_type

from eess_crossvalidate import (
    Corpus,
    Correspondence,
    CorrespondenceConditions,
    CorrespondenceRule,
    ElementInfo,
    ExtractedCitation,
    FeatureSet,
    FileEntry,
    MdDocument,
    Receipt,
    SelectionDict,
    correspondence,
    files,
    pattern,
    scenario_citations_resolve,
    table_er_agree,
)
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


def named(file: FileEntry) -> ElementInfo:
    # A file is handed as its two paths (plan 1075).
    assert_type(file.path, str)
    assert_type(file.abs_path, str)
    return {"name": file.path, "file": file.path, "line": 1}


def of_a_row(row: int) -> ElementInfo:
    return {"name": str(row)}


adrs = files(glob="adr/*.md", label="ADR file", identify=named)
assert_type(adrs, SelectionDict[FileEntry])
assert_type(files(glob=["adr/*.md"], cwd="docs", ignore=["**/draft-*"], label="ADR file", identify=named), SelectionDict[FileEntry])
rows: SelectionDict[int] = {"elements": [1, 2], "label": "index row", "identify": of_a_row}
both = correspondence(left=rows, right=adrs)
assert_type(both, Correspondence[int, FileEntry])
assert_type(both.should(), CorrespondenceConditions[int, FileEntry])
assert_type(both.be_complete(), CorrespondenceRule[int, FileEntry])
assert_type(both.should().be_complete(direction="left-to-right").and_should(), CorrespondenceConditions[int, FileEntry])
# A function of a check is typed by the side it is asked of.
assert_type(both.preserve_relations(left=lambda row: [str(row + 1)], right=lambda file: [file.path], direction="both"), CorrespondenceRule[int, FileEntry])
assert_type(both.be_complete().because("the index is how a record is found").rule(id="adr/index").excluding("003"), CorrespondenceRule[int, FileEntry])
assert_type(both.be_complete().violations(), Receipt)
assert_type(correspondence(left=rows, right=adrs, match_by=lambda row, file: file.path.startswith(str(row))), Correspondence[int, FileEntry])
