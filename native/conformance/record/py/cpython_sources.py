"""Writes the sources of the case set `cases/py-parse/cpython`: what CPython's own tests of its grammar
and its compiler give to it, valid and not, which neither Ruff nor eess-py wrote (plan 0686, task 7).

    python3.15 -I cpython_sources.py <a clone of CPython that holds the commit below>

The files are CPython 3.15's and in its grammar, so it is what reads them.

A source is a string in one of the test files below that could be code, or an example of a doctest in one,
its common indentation taken off, once however often it is there, and named by the file and the line it is
on. No test is run. The set has no `inputs/`: some five thousand sources of a line or two are read, and kept,
as one file. `parse.py` then records CPython's answer to each. CPython's licence is copied beside them.
"""

import ast
import collections
import doctest
import json
import pathlib
import subprocess
import sys
import textwrap

SET = pathlib.Path(__file__).resolve().parents[2] / "cases" / "py-parse" / "cpython"
# The commit of the tag v3.15.0.
COMMIT = "d220409a13b77de7a6c30abe16ea90db01528edc"
TESTS = """
test_ast/test_ast test_compile test_coroutines test_dictcomps test_eof test_except_star test_exception_group
test_exceptions test_fstring test_future_stmt/test_future test_generators test_genexps test_global test_grammar
test_keywordonlyarg test_lazy_import/__init__ test_listcomps test_named_expressions test_patma
test_positional_only_arg test_scope test_setcomps test_source_encoding test_string_literals test_symtable
test_syntax test_tokenize test_tstring test_type_aliases test_type_annotations test_type_params
test_unpack_ex test_unparse
""".split()
# Longer than this, a string is a test's text of another kind.
LONGEST = 4000


def strings(test: ast.Module) -> list[tuple[int, str]]:
    """The strings of `test` that could be code, and the examples of its doctests, each with its line."""
    found = []
    for node in ast.walk(test):
        if not isinstance(node, ast.Constant) or not isinstance(node.value, str):
            continue
        text = node.value
        if ">>> " in text:
            try:
                examples = doctest.DocTestParser().get_examples(text)
            except ValueError:  # An example the test means to be malformed.
                continue
            found += [(node.lineno + example.lineno, example.source) for example in examples]
        # A word alone tells nothing.
        elif any(c in text for c in "\n=([:{ "):
            found.append((node.lineno, text))
    return found


def main() -> None:
    if sys.version_info[:2] != (3, 15):
        sys.exit("the test files are CPython 3.15's: run this with python3.15")

    def show(path: str) -> str:
        return subprocess.run(
            ["git", "-C", sys.argv[1], "show", f"{COMMIT}:{path}"], check=True, capture_output=True, encoding="utf-8"
        ).stdout

    cases, seen = [], set()
    for test in TESTS:
        on_line: collections.Counter[int] = collections.Counter()
        for line, text in strings(ast.parse(show(f"Lib/test/{test}.py"))):
            source = textwrap.dedent(text)
            # A lone surrogate is no source: no bytes in UTF-8 are its.
            is_text = not any("\ud800" <= c <= "\udfff" for c in source)
            if source.strip() and len(source) <= LONGEST and is_text and source not in seen:
                seen.add(source)
                on_line[line] += 1
                again = f"#{on_line[line]}" if on_line[line] > 1 else ""
                cases.append({"file": f"{test}.py:{line}{again}", "source": source})
    SET.mkdir(exist_ok=True)
    (SET / "cases.json").write_text(json.dumps({"cases": cases}), encoding="utf-8")
    (SET / "LICENSE").write_text(show("LICENSE"), encoding="utf-8")
    print(f"{len(cases)} sources of CPython at {COMMIT}")


if __name__ == "__main__":
    main()
