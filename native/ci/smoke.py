"""ADR-025 clause 11's load-and-judge check for the Python wheel (finding 4150): as smoke.mjs. The
wheel is installed (pip, from the file), so the module is imported as an installed package.

    python smoke.py <expected.json>
"""
import json, pathlib, platform, re, sys

try:
    import eess_binding as b
except ImportError as e:
    print(f"no library loaded: {e}", file=sys.stderr)
    sys.exit(1)
version = json.loads(b.version())
if version["planted"]:
    print("a library with the planted panics is never published", file=sys.stderr)
    sys.exit(1)
if version["unwinds"] is not True:
    print("a library that aborts on a panic would end its host", file=sys.stderr)
    sys.exit(1)
here = pathlib.Path(__file__).parent
cases = json.loads((here / "smoke-requests.json").read_text(encoding="utf-8"))["cases"]


def blank(s):
    # Timings blanked, also inside a judged answer's stdout, where the quotes are escaped.
    return re.sub(r'(\\?"ms\\?":)[0-9.eE+-]+', r'\g<1>0', s)


got = []
for c in cases:
    e = b.Engine()
    for r in c["requests"]:
        a = e.judge(json.dumps(r, separators=(",", ":"), ensure_ascii=False))
    got.append(blank(a))
if sys.argv[1] == "--record":
    print(json.dumps(got, indent=1))
    sys.exit(0)
expected = json.loads(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
failed = 0
for c, g, x in zip(cases, got, expected):
    ok = g == x
    failed += 0 if ok else 1
    print(("same       " if ok else "DIFFERENT  ") + c["name"] + ("" if ok else f"\n  got      {g}\n  expected {x}"))
print(json.dumps({"version": version, "platform": f"{sys.platform}-{platform.machine()}", "python": platform.python_version(), "failed": failed}))
sys.exit(0 if failed == 0 else 1)
