"""The wide comparison (plan 0686, tasks 20 and 21): eess-py-native's facts of every Python file of six
real projects, pinned, against CPython's, read by the same oracle as the committed cases
(`facts.py`) on each interpreter given. Nothing is committed: the projects and the answers live in a
cache folder, `~/.cache/eess-py-wide` unless `--cache` says otherwise.

    python3 -I wide.py clone
    python3 -I wide.py compare <python> [<python> ...] [--update]

`clone` fetches each project at its pinned commit (a shallow clone; Ruff's resources only) and checks
the commit. `compare` records CPython's answer for every `.py` and `.pyi` file on each interpreter,
in parallel, never running a file (`ast`, `symtable`, `compile`, `dis`, `tokenize`); runs the native
example (`cargo run --release --example wide`) on the same files for the interpreter's version;
compares them as `tests/facts_cases.rs` does; and prints, per version, the files and facts compared
and each kind of difference with a few examples, writing all of them to `report-<version>.json`.
It checks each project's pinned commit first, prints what it does not compare because CPython
leaves no answer, and holds each version's counts (files, facts, each kind, the known ones among
them, and what is not compared) to `wide-expected.json`: any change is red until `--update` records
it on purpose. It exits non-zero when any file differs or a count changed. `cargo` must be on the
PATH.
"""

import argparse
import collections
import importlib.util
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import time

HERE = pathlib.Path(__file__).resolve().parent
# Each version's counts, recorded (`compare --update`) and compared on every run.
EXPECTED = HERE / "wide-expected.json"
NATIVE = HERE.parents[2]

# name: (repository, tag, commit, sparse paths or None)
CORPORA = {
    "fastapi": ("https://github.com/fastapi/fastapi", "0.165.0", "05e6df7e906c3decba377c37548019973f40bf15", None),
    "pydantic": ("https://github.com/pydantic/pydantic", "v2.14.4", "1642a816171707dd8c58da6fff8061a59348402c", None),
    "django": ("https://github.com/django/django", "6.1.3", "f16e25dcb9fe55734ba4ea2b00ac34405b7df74a", None),
    "attrs": ("https://github.com/python-attrs/attrs", "26.1.0", "7bfc49e9b22d5ba25b6e429524c3d49fee27cb36", None),
    "ruff": ("https://github.com/astral-sh/ruff", "0.17.6", "a7ba68b4919e56b6af949a42b2da38fe4eec67a9", ["/crates/*/resources/"]),
    # Added on the owner's word, 2026-12-13: optional dependencies, lazy `__getattr__` modules, a monorepo.
    "langchain": ("https://github.com/langchain-ai/langchain", "langchain-core==1.9.4", "4ff349f6f030ec4b6aefb0813f65077980d0b283", None),
}

# Runs in the interpreter being recorded: the oracle on each file of a list, in this one process,
# each file in fresh globals, one line of JSON per file.
DRIVER = r"""
import contextlib, io, json, sys, warnings
# What the compiler warns of (an invalid escape, `is` with a literal) is no answer.
warnings.simplefilter("ignore")
oracle = compile(open(sys.argv[1], encoding="utf-8").read(), "facts-oracle", "exec")
with open(sys.argv[2], encoding="utf-8") as files, open(sys.argv[3], "w", encoding="utf-8") as out:
    for path in files.read().splitlines():
        buffer = io.StringIO()
        sys.argv[1:] = [path]
        try:
            with contextlib.redirect_stdout(buffer):
                exec(oracle, {"__name__": "__main__"})
        except SystemExit:
            pass
        except BaseException as error:
            buffer = io.StringIO(json.dumps({"recorder error": f"{type(error).__name__}: {error}"}))
        sys.argv[1:] = [sys.argv[1]]
        text = buffer.getvalue().strip() or json.dumps({"recorder error": "no answer"})
        out.write(json.dumps({"file": path, "answer": json.loads(text)}) + "\n")
"""

# A file whose bytes are not UTF-8, or whose cookie names another codec, whatever CPython makes of it.
DECLINED = "declined for its encoding"
# Kinds of difference a later task closes, with it, and the one that is a decision.
KNOWN = {
    "CPython refuses, eess-py reads": "plan 0686 task 7, part (c): what is left of the compiler's errors (bug 0694)",
    DECLINED: "plan 0686, decision 3: eess-py reads UTF-8, and ASCII under an ASCII cookie, and declines any other file by name",
}

LISTS = ["imports", "defs", "type_aliases", "variables", "calls", "references", "handlers", "all",
         "lazy_modules", "aliases", "stores", "imported", "values", "comments"]


def oracle() -> str:
    # Read from `facts.py`, writing no bytecode beside it.
    sys.dont_write_bytecode = True
    spec = importlib.util.spec_from_file_location("facts_recorder", HERE / "facts.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.ORACLE


def clone(cache: pathlib.Path) -> None:
    cache.mkdir(parents=True, exist_ok=True)
    for name, (url, tag, commit, sparse) in CORPORA.items():
        folder = cache / name
        if not folder.exists():
            if sparse:
                subprocess.run(["git", "clone", "-q", "--depth", "1", "--branch", tag, "--filter=blob:none",
                                "--no-checkout", url, str(folder)], check=True)
                subprocess.run(["git", "-C", str(folder), "sparse-checkout", "set", "--no-cone", *sparse], check=True)
                subprocess.run(["git", "-C", str(folder), "checkout", "-q", tag], check=True)
            else:
                subprocess.run(["git", "clone", "-q", "--depth", "1", "--branch", tag, url, str(folder)], check=True)
        head = subprocess.run(["git", "-C", str(folder), "rev-parse", "HEAD"], check=True,
                              capture_output=True, text=True).stdout.strip()
        if head != commit:
            sys.exit(f"{name}: at {head}, pinned at {commit}")
        print(f"{name:10} {tag:24} {commit[:12]}")


def files(cache: pathlib.Path) -> list[str]:
    found = []
    for name in CORPORA:
        folder = cache / name
        if not folder.exists():
            sys.exit(f"{name} is not cloned: run `wide.py clone`")
        found += [str(p) for p in folder.rglob("*") if p.suffix in (".py", ".pyi") and ".git" not in p.parts and p.is_file()]
    return sorted(found)


def interpreter_version(python: str) -> str:
    out = subprocess.run([python, "-I", "-c", "import platform; print(platform.python_version())"],
                         check=True, capture_output=True, text=True).stdout.strip()
    return out


def record(python: str, paths: list[str], work: pathlib.Path) -> dict:
    """CPython's answers, by file: the oracle in one process per CPU, each on a share of the files."""
    (work / "oracle.py").write_text(oracle(), encoding="utf-8")
    (work / "driver.py").write_text(DRIVER, encoding="utf-8")
    shares = max(1, os.cpu_count() or 1)
    processes = []
    for index in range(shares):
        share = paths[index::shares]
        listed, out = work / f"files-{index}.txt", work / f"cpython-{index}.jsonl"
        listed.write_text("\n".join(share), encoding="utf-8")
        processes.append((subprocess.Popen([python, "-I", str(work / "driver.py"), str(work / "oracle.py"),
                                            str(listed), str(out)], cwd=work), out))
    answers = {}
    for process, out in processes:
        if process.wait() != 0:
            sys.exit(f"{python}: the recorder stopped ({process.returncode})")
        for line in out.read_text(encoding="utf-8").splitlines():
            row = json.loads(line)
            answers[row["file"]] = row["answer"]
    return answers


def native(minor: str, paths: list[str]) -> dict:
    result = subprocess.run(
        ["cargo", "run", "-q", "--release", "--offline", "--locked", "-p", "eess-py-native", "--example", "wide", "--", minor],
        cwd=NATIVE, input="\n".join(paths), capture_output=True, text=True,
    )
    if result.returncode != 0:
        sys.exit("the native example stopped:\n" + result.stderr[-2000:])
    return {row["file"]: row["answer"] for row in map(json.loads, filter(None, result.stdout.split("\n")))}


def without_removed(want: dict, got: dict) -> dict:
    """As `tests/facts_cases.rs` compares: what CPython leaves no answer for is not compared, and
    counted (`exempt`)."""
    want = dict(want)
    # What only the rules' evaluator reads is no field of the facts.
    for unwritten in ("typing_reads", "made"):
        want.pop(unwritten, None)
    removed = {tuple(place) for place in want.pop("removed", [])}
    for name in ("calls", "references"):
        for mine, theirs in zip(got.get(name, []), want.get(name, [])):
            if (theirs["line"], theirs["col"]) in removed:
                mine["lookup"] = theirs.get("lookup")
                EXEMPT["lookups in removed code"] += 1
    unknown = want.pop("type_ignores_unknown", None)
    if unknown is not None:
        lines = None if unknown is True else set(unknown)
        kept = [c for c in got.get("comments", []) if c["kind"] != "type_ignore" or (lines is not None and c["line"] not in lines)]
        EXEMPT["type: ignore comments CPython cannot read"] += len(got.get("comments", [])) - len(kept)
        got["comments"] = kept
    return want


EXEMPT = collections.Counter()


def kind_of(want: dict, got: dict) -> tuple[str, str]:
    """What kind of difference this is, and where it first shows."""
    if "recorder error" in want:
        return "the recorder failed", want["recorder error"][:160]
    if got.get("declined") in ("encoding", "not-utf-8"):
        return DECLINED, ""
    refused = got.get("not read") or got.get("declined")
    if "error" in want:
        return ("both refuse", "") if refused else ("CPython refuses, eess-py reads", want.get("message", ""))
    if refused:
        return "eess-py refuses, CPython reads", refused[:160]
    for name in LISTS:
        a, b = want.get(name, []), got.get(name, [])
        if a != b:
            if len(a) != len(b):
                return f"{name}: count", f"CPython {len(a)}, native {len(b)}"
            for x, y in zip(a, b):
                if x != y:
                    fields = sorted(k for k in set(x) | set(y) if x.get(k) != y.get(k))
                    return f"{name}: {', '.join(fields)}", f"line {x.get('line')}: CPython {json.dumps({k: x.get(k) for k in fields})}, native {json.dumps({k: y.get(k) for k in fields})}"
    if want.get("scopes") != got.get("scopes"):
        return "scopes", ""
    return "same", ""


def check_pins(cache: pathlib.Path) -> None:
    """Each project at its pinned commit: a cache at another one compares the wrong corpus."""
    for name, (_, _, commit, _) in CORPORA.items():
        head = subprocess.run(["git", "-C", str(cache / name), "rev-parse", "HEAD"],
                              capture_output=True, text=True).stdout.strip()
        if head != commit:
            sys.exit(f"{name}: at {head or 'no commit'}, pinned at {commit}: run `wide.py clone`")


def compare(cache: pathlib.Path, pythons: list[str], update: bool) -> int:
    check_pins(cache)
    paths = files(cache)
    print(f"{len(paths)} files in {len(CORPORA)} projects")
    expected = json.loads(EXPECTED.read_text(encoding="utf-8")) if EXPECTED.exists() else {}
    failed = False
    for python in pythons:
        full = interpreter_version(python)
        minor = ".".join(full.split(".")[:2])
        started = time.time()
        with tempfile.TemporaryDirectory(prefix="eess-py-wide-") as tmp:
            cpython = record(python, paths, pathlib.Path(tmp))
        recorded = time.time() - started
        started = time.time()
        ours = native(minor, paths)
        read = time.time() - started
        kinds = collections.defaultdict(list)
        facts = 0
        EXEMPT.clear()
        for path in paths:
            want, got = cpython[path], ours[path]
            if not ({"error", "recorder error"} & set(want) or {"not read", "declined"} & set(got)):
                want = without_removed(want, got)
            facts += sum(len(want.get(name, [])) for name in LISTS)
            agree = want == got
            kind, example = ("same", "") if agree else kind_of(want, got)
            if kind == "same" and not agree:
                kind = "other"
            kinds[kind].append((path, example))
        differ = sum(len(v) for k, v in kinds.items() if k not in ("same", "both refuse") and k not in KNOWN)
        print(f"\nCPython {full}: {len(paths)} files, {facts} facts; recorded in {recorded:.0f} s, native in {read:.0f} s")
        for kind, found in sorted(kinds.items(), key=lambda item: -len(item[1])):
            print(f"  {len(found):6}  {kind}" + (f"  (known: {KNOWN[kind]})" if kind in KNOWN else ""))
            if kind not in ("same", "both refuse") and kind not in KNOWN:
                for path, example in found[:3]:
                    print(f"            {pathlib.Path(path).relative_to(cache)}  {example}"[:300])
        print("  not compared, as CPython leaves no answer:")
        for what, count in sorted(EXEMPT.items()):
            print(f"  {count:6}  {what}")
        report = cache / f"report-{minor}.json"
        report.write_text(json.dumps({k: [[str(pathlib.Path(p).relative_to(cache)), e] for p, e in v]
                                      for k, v in kinds.items() if k != "same"}, indent=1), encoding="utf-8")
        print(f"  {differ} files differ; every difference in {report}")
        failed |= differ > 0
        # The ratchet: the files, each kind's count (the known ones among them) and what is not
        # compared, as recorded; any change is red until `--update` records it on purpose.
        counts = {"files": len(paths), "facts": facts, "kinds": {k: len(v) for k, v in sorted(kinds.items())},
                  "not compared": dict(sorted(EXEMPT.items()))}
        if update:
            expected[minor] = counts
        elif expected.get(minor) != counts:
            print(f"  the counts differ from {EXPECTED.name}:\n    recorded {json.dumps(expected.get(minor))}\n    now      {json.dumps(counts)}")
            failed = True
    if update:
        EXPECTED.write_text(json.dumps(expected, indent=1, sort_keys=True) + "\n", encoding="utf-8")
        print(f"\n{EXPECTED.name} written")
    return 1 if failed else 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--cache", type=pathlib.Path, default=pathlib.Path.home() / ".cache" / "eess-py-wide")
    parser.add_argument("command", choices=["clone", "compare"])
    parser.add_argument("pythons", nargs="*")
    parser.add_argument("--update", action="store_true", help="record the counts in wide-expected.json")
    args = parser.parse_args()
    if args.command == "clone":
        clone(args.cache)
        return 0
    if not args.pythons:
        parser.error("compare needs at least one interpreter")
    return compare(args.cache, args.pythons, args.update)


if __name__ == "__main__":
    sys.exit(main())
