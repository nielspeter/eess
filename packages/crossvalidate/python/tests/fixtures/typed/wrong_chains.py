"""Calls that are wrong, each on a line of its own with the error mypy `--strict` must give it (plan 0686, task 87), whole: a call
refused for another reason than its own proves nothing. `tests/test_crossvalidate_types.py` holds the errors of this file to these
comments, none more and none less."""

from __future__ import annotations

from typing import assert_type

from eess_crossvalidate import Corpus, ElementInfo, FileEntry, MdDocument, SelectionDict, correspondence, files, pattern, scenario_citations_resolve, table_er_agree
from eess_gherkin import features
from eess_md import corpus

c = corpus(roots=["docs/**"])
f = features(roots=["specs/**"])

scenario_citations_resolve(f, f)  # E: Argument 1 to "scenario_citations_resolve" has incompatible type "FeatureSet"; expected "Corpus"  [arg-type]
scenario_citations_resolve(c)  # E: Too few arguments for "scenario_citations_resolve"  [call-arg]
scenario_citations_resolve(c, f, report="throw")  # E: Argument "report" to "scenario_citations_resolve" has incompatible type "Literal['throw']"; expected "Literal['return', 'raise', 'warn']"  [arg-type]
scenario_citations_resolve(c, f, directory="docs/**")  # E: Unexpected keyword argument "directory" for "scenario_citations_resolve"  [call-arg]
assert_type(scenario_citations_resolve(c, f), Corpus)  # E: Expression is of type "Receipt", not "Corpus"  [assert-type]


def numbered(doc: MdDocument) -> int:
    return 1


def of_a_text(doc: str) -> str | None:
    return None


def paths(line: str) -> list[str]:
    return []


table_er_agree(c, table={"section": pattern("Properties"), "name": pattern("Name")}, entity=numbered)  # E: Argument "entity" to "table_er_agree" has incompatible type "Callable[[MdDocument], int]"; expected "Callable[[MdDocument], str | None]"  [arg-type]
table_er_agree(c, table={"section": pattern("Properties"), "name": pattern("Name")}, entity=of_a_text)  # E: Argument "entity" to "table_er_agree" has incompatible type "Callable[[str], str | None]"; expected "Callable[[MdDocument], str | None]"  [arg-type]
table_er_agree(c, table={"section": pattern("Properties"), "name": pattern("Name")})  # E: Missing named argument "entity" for "table_er_agree"  [call-arg]
table_er_agree(c, table={"section": pattern("Properties")}, entity=lambda doc: None)  # E: Missing key "name" for TypedDict "TableErAgreeTable"  [typeddict-item]
scenario_citations_resolve(c, f, extract=paths)  # E: Argument "extract" to "scenario_citations_resolve" has incompatible type "Callable[[str], list[str]]"; expected "Callable[[str], list[ExtractedCitation]]"  [arg-type]


def a_number(row: int) -> ElementInfo:
    return {"name": str(row)}


def a_file(file: FileEntry) -> ElementInfo:
    return {"name": file.path}


def no_name(file: FileEntry) -> str:
    return file.path


rows: SelectionDict[int] = {"elements": [1], "label": "index row", "identify": a_number}
both = correspondence(left=rows, right=files(glob="adr/*.md", label="ADR file", identify=a_file))
both.check()  # E: "Correspondence[int, FileEntry]" has no attribute "check"  [attr-defined]
both.should().violations()  # E: "CorrespondenceConditions[int, FileEntry]" has no attribute "violations"  [attr-defined]
both.be_complete(direction="up")  # E: Argument "direction" to "be_complete" of "CorrespondenceConditions" has incompatible type "Literal['up']"; expected "Literal['both', 'left-to-right', 'right-to-left']"  [arg-type]
both.preserve_relations(left=lambda row: [row.path], right=lambda file: [file.path])  # E: "int" has no attribute "path"  [attr-defined]
correspondence(left=rows)  # E: Missing named argument "right" for "correspondence"  [call-arg]
files(glob="adr/*.md", label="ADR file", identify=no_name)  # E: Argument "identify" to "files" has incompatible type "Callable[[FileEntry], str]"; expected "Callable[[FileEntry], ElementInfo]"  [arg-type]
files(glob="adr/*.md", identify=a_file)  # E: Missing named argument "label" for "files"  [call-arg]
