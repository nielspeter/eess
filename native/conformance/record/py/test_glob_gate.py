"""The evaluator's gate never knows better than the evaluator's reader (plan 0686, task 107; the review of its second pull
request, B1 and S2): wherever `rules.may_match_under` says that a glob cannot match under a folder, `rules.glob_regex`
matches no path under that folder. The engine's twin is `where_the_gate_says_no_the_reader_matches_nothing_under_the_folder`
(`native/crates/eess-py-native/src/globs.rs`), over the same globs, folders and paths. Run by CI beside the wide
comparison's exits; standard library only.

    python3 -I native/conformance/record/py/test_glob_gate.py
"""

import importlib.util
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent

#: The globs of the review, as it wrote them: its probes of the gate, of the reader's stars and of the remedy.
REVIEWED = [
    'env/**', 'env/lib/*.py', 'en*/**', 'e?v/**', '[e]nv/**', 'en\\v/**', './env/**', '././env/**', '**/site.py', '**/lib/**',
    '*/lib/site.py', 'env/**/site.py', '{env,x}/**', '!(app)/lib/**', '@(env)/**', '+(e|n|v)/**', 'env', 'env/', 'env/lib',
    'env/lib/', 'node_modules/**', 'node_modules/*/y.py', '**/node_modules/**', 'app/**/n.py', 'app/sub/node_modules/n.py',
    'app/sub/*/n.py', 'app/*/node_modules/**', 'app/sub/node_modules', 'app/sub/node_modules/**', 'deep/**/x.py',
    'deep/a/b/env2/**', 'deep/*/*/env2/x.py', 'deep/a/b/*/x.py', 'deep/a/**/x.py', '.hidden/**', '.hid*/**', '*/z.py',
    '**/z.py', '[.]hidden/**', 'big/**', 'big/lib/f00.py', 'b*/lib/**', '**/f00.py', 'big/lib/nothere.py', 'bi/**', 'big',
    'mid/**', '**/m00.py', 'en.v/**', 'en.v/q.py', 'en?v/**', 'link/**', 'l*/**', 'outlink/**', '**.py', 'env**/site.py',
    'env/lib/**/', 'env//lib/**', 'ENV/**', 'env\\lib\\**', '**/env/**', '**/lib/*', '*/*/site.py', 'e*/l*/s*.py',
    'env*/lib/**', 'envy/**', 'nothere/**', '**/nothere.py', '*/pkg/**', 'n*/**/y.py', 'env/lib/site.py', 'env/l[i]b/s?te.py',
    'en[!x]/**', 'en[^x]/**', 'env/lib/!(a).py', 'deep/a/b/env2', '**/env2/**', '*/a/b/env2/x.py', 'd*/**/env2/*.py',
    'app/../env/**', '/env/**', '**.x.py', '**.gen.py', '**.*', '**.p?', '**.{x,gen}.py', 'a/**.x.py', '**/.x.py', '**x.py',
    '**-x.py', '**site.py', 'app/s**/m.py', 'app/**b/__init__.py', 'a**/__init__.py', 'a**.py', '**/legacy.py',
    'app/**/legacy.py', '{app,lib}/**/legacy.py', '@(app|lib)/**/legacy.py', '!(node_modules)/**/legacy.py',
    '[al]*/**/legacy.py', '*/legacy.py', 'legacy/**',
]
FOLDERS = ["env", "big", "node_modules", ".hidden", "app/sub/node_modules", "deep/a/b/env2", "en.v", "a.b"]
UNDER = ["x.py", "lib/site.py", "b/c.x.py", "b/d.gen.py", "b/e-x.py", ".d/e.py", "a/.a", "a.b", "a/a/a.b", "env/x.py", "legacy.py", "pkg/y.py",
         "z.py", "lib/a/b/c.py"]
NAMES = ["**", "*", "a", ".a", "a.b", "env", "e*", "**.py", "**x", "x**", "?nv", "[e]nv", "*.x.py", "..", "lib"]


def main() -> int:
    spec = importlib.util.spec_from_file_location("rules", HERE / "rules.py")
    assert spec is not None and spec.loader is not None
    rules = importlib.util.module_from_spec(spec)
    sys.modules["rules"] = rules
    spec.loader.exec_module(rules)
    globs = list(REVIEWED)
    for one in NAMES:
        globs.append(one)
        for two in NAMES:
            globs.append(f"{one}/{two}")
            globs.extend(f"{one}/{two}/{three}" for three in NAMES)
    said_no, wrong = 0, []
    for glob in globs:
        reader = rules.glob_regex(glob)
        for folder in FOLDERS:
            if rules.may_match_under(glob, folder):
                continue
            said_no += 1
            wrong += [f"{glob} matches {folder}/{file}" for file in UNDER if reader.match(f"{folder}/{file}")]
    faults = [f"the gate says that this cannot match under the folder: {each}" for each in wrong]
    if said_no < 5_000:
        faults.append(f"the gate said no {said_no} times of {len(globs)} globs: it is asked of too little to hold anything")
    # The two of the review: a `**` joined to a dot crosses folders, so the gate may not say that it cannot.
    for glob in ("**.x.py", "**.gen.py"):
        if not rules.may_match_under(glob, "env"):
            faults.append(f"the gate says that {glob} cannot match under `env`")
    if not rules.glob_regex("**.x.py").match("env/b/c.x.py"):
        faults.append("the reader no longer lets `**.x.py` cross folders")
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
        print(f"glob gate: OK — {len(globs)} globs against {len(FOLDERS)} folders; where the gate said no ({said_no} times) the reader matched no path")
    return 1 if faults else 0


if __name__ == "__main__":
    sys.exit(main())
