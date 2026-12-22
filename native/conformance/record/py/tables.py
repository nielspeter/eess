"""Records what differs between the CPythons eess-py claims in the tables of the interpreter's own
(plan 0686, tasks 6 to 8): which character names a string literal's `\\N{…}` reads, which characters
a name may hold and which are printed, which all follow its Unicode version
(`unicodedata.unidata_version`), and which names of a coding cookie are its UTF-8 and its ASCII codec
(`encodings.aliases`).

    python3 tables.py <python> [<python> ...]            writes the two files below
    python3 tables.py --check <python> [<python> ...]    says whether they are what it would write

The interpreters are given oldest first, one for each version eess-py claims. It writes:

- `crates/eess-py-native/src/tables.rs`: what each version reads that the one before it does not.
  Ruff's tables, vendored, hold every name of the newest Unicode, so only the version each was added
  in is recorded: ranges of code points, the aliases added for characters that were there, and the
  cookies' names. Of the characters of a name, and of those printed, all are recorded: Ruff reads a
  name by a newer Unicode than any of the interpreters.
- `conformance/cases/py-names/cases.json`: for each version, how many of all those names it reads and
  the hash of their list, and the same of its codecs' names, of the characters that a name may hold
  and may begin with, and of those printed, so each table is held to all there are with no interpreter
  there.

A name is asked of the interpreter as a source asks it: the literal `"\\N{<name>}"` compiled. The
names asked are the newest interpreter's (`unicodedata.name` of each code point) and the aliases of
the vendored `NameAliases.txt`. A name one version reads and a later one does not would need a table
of another shape, so it stops the recording.
"""

import hashlib
import json
import pathlib
import subprocess
import sys

NATIVE = pathlib.Path(__file__).resolve().parents[3]
CRATE = NATIVE / "crates/eess-py-native"
TABLE = CRATE / "src/tables.rs"
CASES = NATIVE / "conformance/cases/py-names/cases.json"
ALIASES = CRATE / "vendor/ruff/ruff_unicode_names2/data/NameAliases.txt"

# Runs in the newest interpreter: each named code point with its name, in order.
NAMES = r"""
import json, unicodedata
names = ((c, unicodedata.name(chr(c), None)) for c in range(0x110000))
print(json.dumps([[c, name] for c, name in names if name is not None]))
"""

# Runs in the interpreter being recorded: which of the names given on standard input a literal reads,
# and its codecs' aliases.
READS = r"""
import encodings.aliases, json, platform, sys, unicodedata
def reads(name):
    try:
        compile('"\\N{' + name + '}"', "name", "eval")
    except SyntaxError:
        return False
    return True
print(json.dumps({
    "python": platform.python_version(),
    "unicode": unicodedata.unidata_version,
    "reads": [reads(name) for name in json.load(sys.stdin)],
    "codecs": {name: codec for name, codec in encodings.aliases.aliases.items()
               if codec in ("utf_8", "utf_8_sig", "ascii")},
    # Outside ASCII, which no version reads otherwise.
    "in_a_name": [c for c in range(0x80, 0x110000) if ("a" + chr(c)).isidentifier()],
    "first_in_a_name": [c for c in range(0x80, 0x110000) if chr(c).isidentifier()],
    "printed": [c for c in range(0x80, 0x110000) if chr(c).isprintable()],
}))
"""


def ask(python: str, script: str, given: object = None):
    out = subprocess.run([python, "-I", "-W", "ignore", "-c", script], input=json.dumps(given),
                         check=True, capture_output=True, text=True)
    return json.loads(out.stdout)


def added(answers: list[dict], read) -> list[set]:
    """What each version reads that the one before it does not; the first version's is all it reads."""
    sets = [set(read(answer)) for answer in answers]
    for before, after, older, newer in zip(sets, sets[1:], answers, answers[1:]):
        if gone := before - after:
            sys.exit(f"{older['python']} reads what {newer['python']} does not: {sorted(gone)[:5]}")
    return [sets[0], *(after - before for before, after in zip(sets, sets[1:]))]


def ranges(points: set[int]) -> list[tuple[int, int]]:
    found: list[tuple[int, int]] = []
    for point in sorted(points):
        if found and found[-1][1] == point - 1:
            found[-1] = (found[-1][0], point)
        else:
            found.append((point, point))
    return found


def rust_version(python: str) -> str:
    return "PyVersion::Py" + "".join(python.split(".")[:2])


def table(answers: list[dict], names: list, aliases: list[str]) -> str:
    versions = [rust_version(answer["python"]) for answer in answers]
    points = added(answers, lambda a: (c for (c, _), read in zip(names, a["reads"]) if read))
    given = added(answers, lambda a: (n for n, read in zip(aliases, a["reads"][len(names):]) if read))
    codecs = added(answers, lambda a: a["codecs"].items())
    in_a_name = added(answers, lambda a: a["in_a_name"])
    printed = added(answers, lambda a: a["printed"])
    recorded = ", ".join(f"{a['python']} (Unicode {a['unicode']})" for a in answers)
    lines = [
        "//! What the CPythons eess-py claims read differently in a string's `\\N{…}` and in a coding cookie,",
        "//! recorded by `conformance/record/py/tables.py` from each interpreter. Do not edit: record it",
        f"//! again. Recorded on CPython {recorded}.",
        "",
        "use crate::PyVersion;",
        "",
        "/// The code points whose names a version's string literals read and those of the version before it do",
        "/// not, by the first and the last of each range; the oldest version's own are not listed.",
        f"pub(crate) const NAMED_SINCE: [(PyVersion, &[(u32, u32)]); {len(points) - 1}] = [",
        *since(versions[1:], points[1:]),
        "];",
        "",
        "/// The characters outside ASCII that a name may hold in a version and may not in the version before it,",
        "/// by the first and the last of each range; the oldest version's are all it has.",
        f"pub(crate) const IN_A_NAME_SINCE: [(PyVersion, &[(u32, u32)]); {len(in_a_name)}] = [",
        *since(versions, in_a_name),
        "];",
        "",
        "/// The characters outside ASCII that a version prints (`str.isprintable`) and the version before it does",
        "/// not, in the same way.",
        f"pub(crate) const PRINTED_SINCE: [(PyVersion, &[(u32, u32)]); {len(printed)}] = [",
        *since(versions, printed),
        "];",
        "",
        "/// The aliases (Unicode's `NameAliases.txt`) a version's string literals read and those of the version",
        "/// before it do not.",
        f"pub(crate) const ALIASED_SINCE: [(&str, PyVersion); {sum(map(len, given[1:]))}] = [",
        *(f"({json.dumps(name)}, {version})," for version, new in zip(versions[1:], given[1:]) for name in sorted(new)),
        "];",
        "",
        "/// The aliases of Python's UTF-8 codec, the ones of its codec that skips a byte-order mark among them, and",
        "/// of its ASCII codec, as `encodings` spells a name it looks up, each with the first version that has it.",
        *(line for const, modules in (("UTF_8", ("utf_8", "utf_8_sig")), ("ASCII", ("ascii",)))
          for line in cookie_names(const, modules, versions, codecs)),
    ]
    source = "\n".join(lines) + "\n"
    return subprocess.run(["rustfmt", "--edition", "2024"], input=source, check=True, cwd=NATIVE,
                          capture_output=True, text=True).stdout


def since(versions: list[str], points: list[set[int]]) -> list[str]:
    return [f"({version}, &[{', '.join(f'(0x{a:X}, 0x{b:X})' for a, b in ranges(new))}]),"
            for version, new in zip(versions, points)]


def cookie_names(const: str, modules: tuple[str, ...], versions: list[str], codecs: list[set]) -> list[str]:
    rows = [(name, version) for version, new in zip(versions, codecs) for name, codec in sorted(new) if codec in modules]
    return [f"pub(crate) const {const}: [(&str, PyVersion); {len(rows)}] = [",
            *(f"({json.dumps(name)}, {version})," for name, version in rows), "];"]


def held(lines: list[str]) -> dict:
    return {"read": len(lines), "sha256": hashlib.sha256("".join(f"{line}\n" for line in lines).encode()).hexdigest()}


def cases(answers: list[dict], asked: list[str]) -> str:
    def answer(of: dict) -> dict:
        read = [name for name, reads in zip(asked, of["reads"]) if reads]
        codecs = sorted(f"{name} {'ascii' if codec == 'ascii' else 'utf_8'}" for name, codec in of["codecs"].items())
        return {"unicode": of["unicode"], **held(read), "codecs": held(codecs),
                **{key: held([f"{point:X}" for point in of[key]]) for key in ("in_a_name", "first_in_a_name", "printed")}}

    minor = [".".join(a["python"].split(".")[:2]) for a in answers]
    return json.dumps({
        "schema": "eess-py-names/1",
        "oracle": "the string literal \"\\N{<name>}\" compiled, for every name the newest interpreter's unicodedata gives a code point, in order, then every alias of Unicode's NameAliases.txt, in the file's order; and `encodings.aliases`, the names of the UTF-8 and the ASCII codec, sorted, each with its codec; and `str.isidentifier` and `str.isprintable` of each character outside ASCII, alone and after an `a`, those that are by their numbers in hexadecimal",
        "recorder": "native/conformance/record/py/tables.py",
        "pythons": {name: a["python"] for name, a in zip(minor, answers)},
        "asked": len(asked),
        "answers": {name: answer(a) for name, a in zip(minor, answers)},
    }, indent=1) + "\n"


def main() -> None:
    check = sys.argv[1:2] == ["--check"]
    pythons = sys.argv[2:] if check else sys.argv[1:]
    if not pythons:
        sys.exit("usage: tables.py [--check] <python> [<python> ...], oldest first")
    names = ask(pythons[-1], NAMES)
    lines = ALIASES.read_text(encoding="utf-8").splitlines()
    aliases = [line.split(";")[1] for line in lines if line and not line.startswith("#")]
    asked = [name for _, name in names] + aliases
    answers = [ask(python, READS, asked) for python in pythons]
    wanted = {TABLE: table(answers, names, aliases), CASES: cases(answers, asked)}
    if check:
        stale = [str(path) for path, text in wanted.items() if path.read_text(encoding="utf-8") != text]
        sys.exit(f"not what is recorded: {', '.join(stale)}" if stale else 0)
    for path, text in wanted.items():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
