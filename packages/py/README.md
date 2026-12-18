# eess-py

Rules about Python code, written in Python and judged by eess's native engine: the Python
dialect of [eess](../../README.md), built by
[plan 0686](../../work/plans/0686-eess-py-the-python-dialect-on-the-native-engine.md).

**In the making, and not on PyPI.** What is here today:

- The builder: `project()`, the subjects (`functions`, `modules`, `calls`, `references`,
  `except_handlers`, `variables`, `comments`), `that()`, the filters, `should()`, the conditions,
  `because()`, `rule(id=…)`, `excluding()`, and what a target is made of (`files`, `modules_named`,
  `stdlib`, `third_party`). It is generated from eess-py's description
  (`native/api/eess-py.json`), typed, and each rule makes its request (`rule.request()`):

  ```python
  from eess_py import modules, modules_named, project

  p = project(".", runs="members")
  rule = (modules(p).that().reside_in("app/**").and_().do_not_reside_in("app/db.py")
          .should().not_import(modules_named("psycopg")).rule(id="db/one-driver"))
  ```

- `eess_py._environment`: what only the interpreter knows (its path as `python -I` gives it, its
  standard library's and builtins' names, the finders and `.pth` lines that run code, and what the
  standard library's modules that a rule names hold), read from the interpreter that runs the rules
  and sent with a rule's request ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)
  clause 1). It is not public API.
- `eess_py._roots`: the project's source roots, each with its reason
  ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 2): what its
  build backend's editable install puts on the path, for the project and each member of a uv
  workspace; what pytest puts there in each run of it (`pythonpath`, and the prepend rule); and the
  folders scripts are run from, which you name. How a workspace of several members runs its tests you
  say too (`runs="members"` or `runs="together"`): no file shows it, and a refusal says what the
  files suggest. Not public API either.
- Its pin on `eess-binding`, eess's native engines for Python, which judges the request.

`.check()` and `eess check` follow (tasks 56 and 57). Until then, a stand-in: save this as
`check.py` and run `python check.py tools/arch_rules.py` from the project's folder, in its
environment. It judges each rule a file's `RULES` holds, prints each finding, and exits 1 on any
finding, a rule that examined nothing, or one the engine refused:

```python
import json, runpy, sys

import eess_binding

red = False
for rule in runpy.run_path(sys.argv[1])["RULES"]:
    answer = eess_binding.parse(eess_binding.judge(json.dumps(rule.request())))
    named = [s["args"][0].get("id") for s in rule.plan()["chain"] if s["name"] == "rule" and s["args"]]
    said = json.loads(answer["stdout"]) if "stdout" in answer else {"examined": 0, "findings": [{"file": "", "line": 0, "message": str(answer)}]}
    print(f"{(named or ['?'])[0]}: examined {said['examined']}, {len(said['findings'])} finding(s)")
    for f in said["findings"]:
        print(f"  {f['file']}:{f['line']} {f['message']}")
    red = red or bool(said["findings"]) or said["examined"] == 0
sys.exit(1 if red else 0)
```

A rule over the test folders of several members is judged here with every member's test roots at
once (several runs in one receipt are task 97's).
The package needs Python 3.12 to 3.15 and the standard library; `eess-binding` ships its
library for CPython with the GIL, on Linux on x64 and arm64 (glibc 2.28 or later) and macOS on arm64,
and refuses every request by name anywhere else, a free-threaded CPython and PyPy among them.

## Trying it from the branch

Build the wheels from the repository, then install them from their files. Building needs the Rust
toolchain `native/rust-toolchain.toml` pins, maturin (or `MATURIN` naming it), Python 3.11 or later to
run `wheels.py`, uv or pip, and the network for hatchling.

```sh
python native/crates/eess-seam-python/wheels.py --out dist/py
uv build --wheel --out-dir dist/py packages/py
python -m venv .venv
.venv/bin/pip install --no-index --find-links dist/py eess-py
```

`uv add ./dist/py/eess_binding-<version>-cp312-abi3-<platform>.whl ./dist/py/eess_py-<version>-py3-none-any.whl`
does the same in a uv project.

## License

MIT
