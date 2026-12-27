"""The evaluator's gate never knows better than the evaluator's reader (plan 0686, task 107; the review of its second pull
request, B1 and S2): wherever `rules.may_match_under` says that a glob cannot match under a folder, `rules.glob_regex`
matches no path under that folder. The engine's twin is `where_the_gate_says_no_the_reader_matches_nothing_under_the_folder`
(`native/crates/eess-py-native/src/globs.rs`), over the same globs, folders and paths: both read `glob_gate_shapes.json`,
beside this file. Run by CI beside the wide comparison's exits; standard library only.

    python3 -I native/conformance/record/py/test_glob_gate.py
"""

import importlib.util
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent

SHAPES = json.loads((HERE / "glob_gate_shapes.json").read_text(encoding="utf-8"))


def main() -> int:
    spec = importlib.util.spec_from_file_location("rules", HERE / "rules.py")
    assert spec is not None and spec.loader is not None
    rules = importlib.util.module_from_spec(spec)
    sys.modules["rules"] = rules
    spec.loader.exec_module(rules)
    folders, under, names = SHAPES["folders"], SHAPES["under"], SHAPES["names"]
    every = names + SHAPES["names of a slash that parts no name"]
    made = list(SHAPES["reviewed"])
    for one in every:
        made.append(one)
        made.extend(f"{one}/{two}" for two in every)
    made.extend(f"{one}/{two}/{three}" for one in names for two in names for three in names)
    globs = [before + glob for before in SHAPES["before each"] for glob in made]
    said_no, wrong = 0, []
    for glob in globs:
        reader = rules.glob_regex(glob)
        for folder in folders:
            if rules.may_match_under(glob, folder):
                continue
            said_no += 1
            wrong += [f"{glob} matches {folder}/{file}" for file in under if reader.match(f"{folder}/{file}")]
    faults = [f"the gate says that this cannot match under the folder: {each}" for each in wrong]
    if said_no < 5_000:
        faults.append(f"the gate said no {said_no} times of {len(globs)} globs: it is asked of too little to hold anything")
    # The reader does match what the gate may not rule out: a `**` joined to a dot, an escaped `/`, a class of one.
    for glob, path in (("**.x.py", "env/b/c.x.py"), ("**.gen.py", "env/b/d.gen.py"), ("app\\/b/c.py", "app/b/c.py"), ("app[/]b/c.py", "app/b/c.py")):
        if not rules.glob_regex(glob).match(path):
            faults.append(f"the reader no longer matches {path} by {glob}")
        if not rules.may_match_under(glob, path.split("/")[0]):
            faults.append(f"the gate says that {glob} cannot match under `{path.split('/')[0]}`")
    # The two shapes on which the reader was not the engine's: a `**` joined to a name is two stars within the name, and a
    # backslash before a letter is what JavaScript's regular expression makes of the two.
    for glob, path in (("env**/site.py", "env/lib/site.py"), ("**site.py", "env/lib/site.py"), ("en\\v/**", "env/x.py")):
        if rules.glob_regex(glob).match(path):
            faults.append(f"the reader matches {path} by {glob}, which the engine's does not")
    if not rules.glob_regex("ap\\p/**").match("app/x.py"):
        faults.append("the reader no longer takes a backslash before a letter of no meaning as that letter")
    for fault in faults:
        print(fault)
    if not faults:
        print(f"glob gate: OK — {len(globs)} globs against {len(folders)} folders; where the gate said no ({said_no} times) the reader matched no path")
    return 1 if faults else 0


if __name__ == "__main__":
    sys.exit(main())
