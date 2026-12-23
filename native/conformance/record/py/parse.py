"""Records CPython's answer for each Python source of a case set: valid, or the error `ast.parse`
raises (plan 0686, "The proof": the oracle of validity is `ast.parse` on CPython 3.12 to 3.15), and of
a valid one the error `compile` raises where it refuses it after the parse, in its symbol table or its
compiler (bug 0694). Each source is read by each interpreter in a process of its own, so a source that
exhausts one cannot touch the next.

    python3 parse.py <case set> <python> [<python> ...]

`<case set>` holds `inputs/**/*.py`, or no `inputs/` and each case's `source` in its `cases.json`
(`cpython_sources.py`); the answers are written to its `cases.json`, keyed by each interpreter's
`major.minor`. The answers are CPython's: never edited, never written from native. Of a
source with a coding cookie the interpreter also says which codec it names, which is what eess-py's
own answer turns on (decision 3): the comparison applies the decision, the record holds the fact.
"""

import concurrent.futures
import hashlib
import json
import pathlib
import subprocess
import sys
import tempfile

# Runs in the interpreter being recorded: a source's coding cookie, as it is written, and the codec it
# names; `None` where it has none. A cookie is what PEP 263 says it is, by its own expressions; its
# codec is what Python's registry finds for the name CPython's tokenizer makes of it (`tokenize`'s copy
# of that), or that name where the registry has none.
COOKIE = r"""
import codecs, re, tokenize
def cookie(source):
    for line in source.removeprefix(codecs.BOM_UTF8).splitlines()[:2]:
        if found := re.match(rb"[ \t\f]*#.*?coding[:=][ \t]*([-\w.]+)", line):
            written = found[1].decode("ascii")
            name = tokenize._get_normal_name(written)
            try:
                return written, codecs.lookup(name).name
            except LookupError:
                return written, name
        if not re.match(rb"[ \t\f]*(?:#|$)", line):
            return None
"""

# Runs in the interpreter being recorded: the answer for one file, as one line of JSON. Only the
# answers CPython gives a source are caught (a syntax error, its subclasses among them, the parser's
# "too complex" `MemoryError`, the `RecursionError` of a tree too deep to build, the decoder's own
# `UnicodeDecodeError`, which the parser lets by for a format spec's text, the `UnicodeEncodeError` of a
# docstring with a surrogate, and the `SystemError` of a fault of the compiler's own); anything else
# stops the recording.
ORACLE = COOKIE + r"""
import ast, json, sys
path = sys.argv[1]
with open(path, "rb") as f:
    source = f.read()
def refusal(read):
    try:
        read()
    except SyntaxError as e:
        return {
            "error": type(e).__name__,
            "message": e.msg,
            "lineno": e.lineno,
            "offset": e.offset,
            "end_lineno": e.end_lineno,
            "end_offset": e.end_offset,
        }
    except (MemoryError, RecursionError, UnicodeDecodeError, UnicodeEncodeError, SystemError) as e:
        return {"error": type(e).__name__, "message": str(e)}
answer = refusal(lambda: ast.parse(source, path)) or {"valid": True}
if "valid" in answer and (after := refusal(lambda: compile(source, path, "exec", dont_inherit=True))):
    answer["compiled"] = after
if found := cookie(source):
    answer["codec"] = found[1]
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


def inputs(folder: pathlib.Path) -> list[dict]:
    """Each file of the set's `inputs/`, pinned to its bytes."""
    cases = []
    for path in sorted((folder / "inputs").rglob("*.py")):
        data = path.read_bytes()
        name = path.relative_to(folder / "inputs").as_posix()
        cases.append({"file": name, "bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()})
    return cases


def main() -> None:
    folder = pathlib.Path(sys.argv[1])
    pythons = sys.argv[2:]
    if not pythons:
        sys.exit("usage: parse.py <case set> <python> [<python> ...]")
    versions = {python: version(python) for python in pythons}
    recorded = folder / "cases.json"
    held = not (folder / "inputs").exists()
    cases = json.loads(recorded.read_text(encoding="utf-8"))["cases"] if held else inputs(folder)

    def answers(case: dict) -> dict:
        if not held:
            path = folder / "inputs" / case["file"]
            return {minor: answer(python, path) for python, (minor, _) in versions.items()}
        with tempfile.NamedTemporaryFile(suffix=".py") as file:
            file.write(case["source"].encode())
            file.flush()
            return {minor: answer(python, pathlib.Path(file.name)) for python, (minor, _) in versions.items()}

    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for case, answered in zip(cases, pool.map(answers, cases)):
            case["answers"] = answered
    doc = {
        "schema": "eess-py-parse/1",
        "oracle": "ast.parse(source bytes, path), then compile() of what it parses, each file in its own process",
        "recorder": "native/conformance/record/py/parse.py",
        "pythons": {minor: full for minor, full in versions.values()},
    }
    if held:
        # A line for each case.
        head = json.dumps(doc, indent=1).removesuffix("\n}")
        lines = ",\n".join(f"  {json.dumps(case, ensure_ascii=False)}" for case in cases)
        text = f'{head},\n "cases": [\n{lines}\n ]\n}}\n'
    else:
        text = json.dumps({**doc, "cases": cases}, indent=1) + "\n"
    recorded.write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
