"""Records CPython's answer for each Python source of a case set: valid, or the error `ast.parse`
raises (plan 0686, "The proof": the oracle of validity is `ast.parse` on CPython 3.12, 3.13 and
3.14). Each source is parsed by each interpreter in a process of its own, so a source that exhausts
one cannot touch the next.

    python3 parse.py <case set> <python> [<python> ...]

`<case set>` holds `inputs/*.py`; the answers are written to its `cases.json`, keyed by each
interpreter's `major.minor`. The answers are CPython's: never edited, never written from native.
"""

import hashlib
import json
import pathlib
import subprocess
import sys

# Runs in the interpreter being recorded: the answer for one file, as one line of JSON. Only the
# answers CPython gives a source are caught (a syntax error, its subclasses among them, the parser's
# "too complex" `MemoryError`, and the `RecursionError` of a tree too deep to build); anything else
# stops the recording.
ORACLE = r"""
import ast, json, sys
path = sys.argv[1]
with open(path, "rb") as f:
    source = f.read()
try:
    ast.parse(source, path)
    answer = {"valid": True}
except SyntaxError as e:
    answer = {
        "error": type(e).__name__,
        "message": e.msg,
        "lineno": e.lineno,
        "offset": e.offset,
        "end_lineno": e.end_lineno,
        "end_offset": e.end_offset,
    }
except (MemoryError, RecursionError) as e:
    answer = {"error": type(e).__name__, "message": str(e)}
print(json.dumps(answer))
"""


def version(python: str) -> tuple[str, str]:
    """The interpreter's `major.minor` and its full version."""
    out = subprocess.run(
        [python, "-I", "-c", "import platform; print(platform.python_version())"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    return ".".join(out.split(".")[:2]), out


def answer(python: str, path: pathlib.Path) -> dict:
    out = subprocess.run(
        [python, "-I", "-c", ORACLE, str(path)], check=True, capture_output=True, text=True
    ).stdout
    return json.loads(out)


def main() -> None:
    folder = pathlib.Path(sys.argv[1])
    pythons = sys.argv[2:]
    if not pythons:
        sys.exit("usage: parse.py <case set> <python> [<python> ...]")
    versions = {python: version(python) for python in pythons}
    cases = []
    for path in sorted((folder / "inputs").glob("*.py")):
        data = path.read_bytes()
        cases.append(
            {
                "file": path.name,
                "bytes": len(data),
                "sha256": hashlib.sha256(data).hexdigest(),
                "answers": {minor: answer(python, path) for python, (minor, _) in versions.items()},
            }
        )
    doc = {
        "schema": "eess-py-parse/1",
        "oracle": "ast.parse(source bytes, path), each file in its own process",
        "recorder": "native/conformance/record/py/parse.py",
        "pythons": {minor: full for minor, full in versions.values()},
        "cases": cases,
    }
    (folder / "cases.json").write_text(json.dumps(doc, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
