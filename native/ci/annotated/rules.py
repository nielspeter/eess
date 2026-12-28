"""A project in a subfolder of its repository, with one finding at `lending/loans.py`, line 3: what `native/ci/annotation.py`
runs `eess check --format github` over, from this folder (bug 1091)."""

from eess_py import project, references

RULES = [
    references(project(".")).that().reside_in("lending/**").should().not_read("os.getenv")
    .rule(id="annotated/one-desk", because="this finding is planted: it shows where an annotation lands"),
]
