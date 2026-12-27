"""Writes the inputs of the chain cases (cases/py-parse/chains/inputs/): chains Ruff's parser builds in a
loop, each link nesting the tree one level deeper, which eess-py-native counts toward its depth guard
(plan 0686, task 4's completion; bug 0688).

    python3 chain_inputs.py <folder>

Then `parse.py` records CPython's answer for each.
"""

import pathlib
import sys

# Each kind of chain, as `x = <start>` and a link repeated.
KINDS = {
    "plus": ("1", " + 1"),
    "calls": ("f", "()"),
    "attributes": ("a", ".b"),
    "subscripts": ("a", "[0]"),
}

INPUTS = {}
for kind, (start, link) in KINDS.items():
    for links in (99, 100, 101):
        INPUTS[f"{kind}-{links}"] = "x = " + start + link * links + "\n"
# An attribute chain in a `match` pattern, built in a loop of the pattern parser.
for links in (99, 100, 101):
    INPUTS[f"case-attributes-{links}"] = "match x:\n    case a" + ".b" * links + ":\n        pass\n"
# The same depth nested by recursion, for comparison: 99 and 100 unary minus signs.
for signs in (99, 100):
    INPUTS[f"minus-{signs}"] = "x = " + "-" * signs + "1\n"
# A long chain: declined, where the tree it builds would overflow a small stack when dropped.
INPUTS["plus-10000"] = "x = 1" + " + 1" * 10_000 + "\n"
# The kinds mixed in one chain, 101 links: `a.b[0](1) + a.b[0](1) + …`.
INPUTS["mixed-101"] = "x = a" + ".b[0]()" * 25 + " + a" * 26 + "\n"


def main() -> None:
    out = pathlib.Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    for name, text in INPUTS.items():
        (out / f"{name}.py").write_text(text, encoding="utf-8", newline="")


if __name__ == "__main__":
    main()
