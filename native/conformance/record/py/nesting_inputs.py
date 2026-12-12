"""Writes the inputs of the nesting cases (cases/py-parse/nesting/inputs/): how deep Python source may
nest before CPython refuses it, and where eess-py-native declines it (plan 0686, task 4; the stack
guard of spike 0687, which wrote these inputs byte for byte).

    python3 nesting_inputs.py <folder>

Then `parse.py` records CPython's answer for each.
"""

import pathlib
import sys


def fstrings(n: int, inner: str) -> str:
    """`inner` inside `n` nested f-strings, their quotes alternating."""
    quotes = ["'", '"']
    s = inner
    for i in range(n):
        s = "f" + quotes[i % 2] + "{" + s + "}" + quotes[i % 2]
    return s


def blocks(depth: int, body: str, keyword: str = "class C:") -> str:
    """`body` inside `depth` nested blocks, each indented one space more."""
    return "".join(" " * i + keyword + "\n" for i in range(depth)) + " " * depth + body + "\n"


def tuples(n: int, inner: str) -> str:
    """`inner` inside `n` nested tuples `(1, …)`."""
    return "(1," * n + inner + ")" * n


INPUTS = {
    # Finding 4126's three inputs.
    "4126a": "x = " + "(" * 201 + "1" + ")" * 201 + "\n",
    "4126b": "x = " + "(" * 100_000 + "1" + ")" * 100_000 + "\n",
    "4126c": "x = " + "-" * 200_000 + "1\n",
    # CPython's tokenizer limits, at the last depth it accepts and one deeper: 200 open brackets
    # (MAXLEVEL; all three kinds), 99 indentation levels (MAXINDENT 100), 149 nested f-strings
    # (MAXFSTRINGLEVEL 150).
    "brackets-200": "x = " + "([{" * 66 + "([" + "1" + "])" + "}])" * 66 + "\n",
    "brackets-201": "x = " + "([{" * 67 + "1" + "}])" * 67 + "\n",
    "indent-99": blocks(99, "pass", "if 1:"),
    "indent-100": blocks(100, "pass", "if 1:"),
    "fstrings-149": "x = " + fstrings(149, "1") + "\n",
    "fstrings-150": "x = " + fstrings(150, "1") + "\n",
    # The shallowest mixes CPython refuses as too complex to parse, by Ruff's count of levels: 186
    # (149 f-strings inside 36 tuples), 201 (200 tuples), 277 (177 tuples inside 99 class blocks).
    "complex-186": "x = " + tuples(36, fstrings(149, "1")) + "\n",
    "complex-201": "x = " + tuples(200, "1") + "\n",
    "complex-277": blocks(99, "x = " + tuples(177, "1")),
    # Which answer wins when a source meets a tokenizer limit after something else: CPython's
    # tokenizer errors win over its parser's syntax errors (it tokenizes the rest of the source to
    # look for one), and over a line nested past eess-py's guard that CPython parses; not over a line
    # CPython refuses as too complex, which stops it first.
    "limit-after-syntax-error": "x = = 1\n" + "y = " + "(" * 201 + "1" + ")" * 201 + "\n",
    "limit-after-deep-line": "x = " + "-" * 150 + "1\n" + "y = " + "(" * 201 + "1" + ")" * 201 + "\n",
    "limit-after-too-complex-line": "x = " + "-" * 7_000 + "1\n" + "y = " + "(" * 201 + "1" + ")" * 201 + "\n",
    # Which answer wins between a syntax error and a line nested past eess-py's guard that CPython
    # parses: the first in the source. A syntax error first is reported; the deep line first is
    # declined, where CPython parses it and reports the syntax error after it.
    "syntax-error-then-deep-line": "x = = 1\n" + "y = " + "-" * 150 + "1\n",
    "deep-line-then-syntax-error": "x = " + "-" * 150 + "1\n" + "y = = 1\n",
    # The parser records the error about an invalid target after the guard's, met inside its value:
    # by place, the target's error is the first.
    "invalid-target-then-deep-value": "1 = " + "-" * 150 + "1\n",
    # A flat chain CPython refuses as too complex to parse: 5,963 `elif` clauses on 3.12, 3.13 and
    # 3.14, and 5,962 accepted. Ruff builds it flat, so the guard does not see it (bug 0690).
    "elif-5962": "if a:\n    pass\n" + "elif a:\n    pass\n" * 5_962,
    "elif-5963": "if a:\n    pass\n" + "elif a:\n    pass\n" * 5_963,
    # The input that needs the most stack of the spike's (149 f-strings around 5,000 unary minus
    # signs): the stack test parses it on a 512 KiB thread.
    "worst-stack": "x = " + fstrings(149, "-" * 5_000 + "1") + "\n",
}


def main() -> None:
    out = pathlib.Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    for name, text in INPUTS.items():
        (out / f"{name}.py").write_text(text, encoding="utf-8", newline="")


if __name__ == "__main__":
    main()
