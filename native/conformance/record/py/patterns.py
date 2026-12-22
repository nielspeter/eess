"""Records what CPython's `re` answers for the patterns an author may write (plan 0686, task 112): the oracle of
`eess_kernel::jsre::pattern_fault`, which refuses those ECMAScript reads otherwise (ADR-027 clause 4).

    python3 -I patterns.py <case set> <python> [<python> ...]

Written to the case set's `cases.json` (`eess-py-patterns/1`, `native/conformance/SCHEMA.md`): the texts, and each
pattern with its flags and what `re.search` found in each text. The patterns are every form of the two languages' syntax
listed here, each alone and most with each quantifier, then `RANDOM` joined of them from a fixed seed. The texts are of
ASCII, and none holds a carriage return, a separator (U+001C to U+001F) or a line break at its end, which no element, file
or message of a finding has held; the two languages' `.`, `\\s`, `$` and `m` differ there, as their classes do beyond
ASCII, and the builder's docstring says so. A backreference is recorded only to a group that always takes part: one to a
group that took none is empty in ECMAScript and no match in Python. Never edited, never written from native.
"""

import json
import pathlib
import random
import subprocess
import sys

RANDOM = 2500
FLAGS = ["", "i", "m", "s"]
LETTERS = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"
ATOMS = ["a", "b", "_", "Z", "A", "z", "N", "0", "1", "7", "-", " ", "/", ".", "x", "^", "$", "]", "}", "\\x41", "\\u0041", "\\012"]
ESCAPES = ["\\" + c for c in LETTERS + "-_ #&~/'\"!%,:;<=>@`(){}[]*+?|^$."]
CLASSES = ["[a-z]", "[^a-z]", "[]a]", "[^]a]", "[]", "[^]", "[\\w.-]", "[\\d_]", "[a\\-z]", "[\\]a]", "[[a]", "[a&&b]", "[\\b]",
           "[^\\w]", "[\\A]", "[\\Z]", "[-a]", "[a-]", "[\\W\\d]", "[a--b]", "[[:alpha:]]", "[\\s\\S]", "[^\\S]", "[{,2}]", "[(?P<a]"]
GROUPS = ["(a)", "(?:a|b)", "(?=a)", "(?!a)", "(?<=a)", "(?<!a)", "(?P<n>a)", "(?<n>a)", "(?i)", "(?i:a)", "(?-i:a)", "(?s:.)",
          "(?x: a )", "(?#c)", "(?>a)", "(|a)", "()", "(a)\\1", "(?P<n>a)(?P=n)", "(a)?(?(1)a|b)"]
REPEATS = ["*", "+", "?", "*?", "+?", "??", "{2}", "{1,2}", "{1,}", "{,2}", "{,}", "{2}?", "*+", "++", "?+", "{a}", "{", "{1,2}+"]
TEXTS = ["", "a", "b", "ab", "aa", "abab", "Z", "A", "z", "a-z", "a.b", "app/models.py", "User.model_config", "A_1", "1", "12", "a b",
         " a", "x{,2}", "a{,2}", "aaa", "{", "}", "]a", "]", "[a]", "-", "\\", "n", "N", "a\nb", "\nB", "B", "0", "7", "d", "w", "P",
         "k", "\b", "\x01", "x41", "u0041", "c", "_", "#", "&", "~", "/", "'", '"', "a]", "^a", "$", "C:\\x", "\t", "\x0b", "\x0c", "(?P<a"]

# Runs in the interpreter being recorded: its answer for each pattern, a `0` or `1` for each text, `null` where it is none.
ORACLE = r"""
import json, re, sys, warnings
warnings.simplefilter("ignore")
asked = json.load(sys.stdin)
flags = {"": 0, "i": re.I, "m": re.M, "s": re.S}
said = []
for source, flag in asked["patterns"]:
    try:
        pattern = re.compile(source, flags[flag])
        said.append("".join("1" if pattern.search(text) else "0" for text in asked["texts"]))
    except re.error:
        said.append(None)
print(json.dumps({"python": sys.version.split()[0], "said": said}))
"""


def patterns() -> list[tuple[str, str]]:
    chance = random.Random(112)
    alone = [*ATOMS, *ESCAPES, *CLASSES, *GROUPS]
    repeated = [a + r for a in ("a", "\\w", "[ab]", "(a)", "(?=a)", "\\b", "^", "|") for r in REPEATS]
    joined = []
    for _ in range(RANDOM):
        parts = []
        for _ in range(chance.randint(2, 4)):
            parts.append(chance.choice(chance.choices((ATOMS, ESCAPES, CLASSES, GROUPS[:17]), (3, 3, 2, 2))[0]))
            parts.append(chance.choice(REPEATS) if chance.random() < 0.3 else "|" if chance.random() < 0.08 else "")
        joined.append(("".join(parts), chance.choice(FLAGS)))
    every = [(source, flag) for source in [*alone, *repeated] for flag in FLAGS]
    return list(dict.fromkeys([*every, *joined]))


def main() -> None:
    case_set, pythons = pathlib.Path(sys.argv[1]), sys.argv[2:]
    asked = {"texts": TEXTS, "patterns": patterns()}
    recorded = {}
    for python in pythons:
        ran = subprocess.run([python, "-I", "-c", ORACLE], input=json.dumps(asked), capture_output=True, text=True, check=True)
        said = json.loads(ran.stdout)
        recorded[said["python"]] = said["said"]
    cases = []
    for index, (source, flag) in enumerate(asked["patterns"]):
        said = {version: answers[index] for version, answers in recorded.items()}
        one = set(said.values())
        # One answer where every version gives it, else each version's (`\z` is 3.14's).
        cases.append([source, flag, one.pop() if len(one) == 1 else said])
    lines = ",\n".join(json.dumps(case, ensure_ascii=True) for case in cases)
    head = json.dumps({"schema": "eess-py-patterns/1", "pythons": sorted(recorded), "texts": TEXTS}, ensure_ascii=True)
    (case_set / "cases.json").write_text(f'{head[:-1]}, "patterns": [\n{lines}\n]}}\n', encoding="utf-8")
    print(f"{len(cases)} patterns over {len(TEXTS)} texts, {len(recorded)} Pythons, {sum(isinstance(c[2], dict) for c in cases)} answered by version")


if __name__ == "__main__":
    main()
