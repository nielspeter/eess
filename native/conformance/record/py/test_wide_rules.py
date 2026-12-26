"""`wide_rules.py compare` says which of its two comparisons differs by how it ends (plan 0686, task 65; bug 1022): 1 where
the engine and the evaluator differ, 3 where they agree and only a recorded count differs, 0 where neither. The comparison's
parts are stood in for, so no project is judged and no engine is built:

    python3 -I native/conformance/record/py/test_wide_rules.py
"""

import contextlib
import importlib.util
import io
import json
import pathlib
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("wide_rules", HERE / "wide_rules.py")
assert spec is not None and spec.loader is not None
wide_rules = importlib.util.module_from_spec(spec)
spec.loader.exec_module(wide_rules)

COUNTS = {"a rule": {"examined": 3, "findings": 1}}
LOADS = {"imports as it loads": 2}
PACKAGES = {"judged": 1, "causes": 0, "of a path": {}}
NAMES = {"modules": 1, "names": 2}
RECORDED = {"rules": {"3.12": {"project": COUNTS}}, "loads": {"project": LOADS}, "packages": PACKAGES, "names": {"3.12": NAMES}}


class Ends(unittest.TestCase):
    def ends(self, *, failed: bool = False, wrongly: bool = False, **now: object) -> tuple[int, str]:
        """How `compare` ends, and what it prints, where a rule's receipt differs (`failed`), a name of the standard
        library is answered `wrongly`, or one of `counts`, `loads`, `packages` and `names` is not the recorded one."""
        found = {"project": {"facts": 0.0, "lines": ["  a line"], "failed": failed, "counts": now.get("counts", COUNTS),
                             "loads": now.get("loads", LOADS), "loaded": "  loaded"}}
        with tempfile.TemporaryDirectory() as tmp:
            expected = pathlib.Path(tmp) / "wide-expected.json"
            expected.write_text(json.dumps(RECORDED), encoding="utf-8")
            stand_ins = {
                (wide_rules, "EXPECTED"): expected,
                (wide_rules.wide, "check_pins"): lambda cache: None,
                (wide_rules.wide, "interpreter_version"): lambda python: "3.12.15",
                (wide_rules, "each_judged"): lambda cache, pythons, minors, only, jobs: [(pythons[0], found)],
                (wide_rules, "packages_as_projects"): lambda cache, python, minor: now.get("packages", PACKAGES),
                (wide_rules.wide_names, "compare"): lambda python, rules, native: (now.get("names", NAMES), ["os.nothing"] if wrongly else []),
            }
            kept = {key: getattr(*key) for key in stand_ins}
            try:
                for (owner, name), value in stand_ins.items():
                    setattr(owner, name, value)
                with contextlib.redirect_stdout(io.StringIO()) as out:
                    code = wide_rules.compare(pathlib.Path(tmp), ["python"], False, [], 1)
            finally:
                for (owner, name), value in kept.items():
                    setattr(owner, name, value)
        return code, out.getvalue()

    def test_agreeing_and_the_recorded_counts_ends_0(self) -> None:
        code, said = self.ends()
        self.assertEqual(code, 0, said)
        self.assertNotIn("differ", said)

    def test_the_engine_and_the_evaluator_differing_ends_1(self) -> None:
        self.assertEqual(self.ends(failed=True)[0], 1)
        code, said = self.ends(wrongly=True)
        self.assertEqual(code, 1, said)
        self.assertIn("WRONGLY", said)

    def test_only_a_recorded_count_differing_ends_3(self) -> None:
        other = {"a rule": {"examined": 3, "findings": 2}}
        for part, value, says in (("counts", other, "the counts differ"), ("loads", {"imports as it loads": 3}, "what loads differs"),
                                  ("packages", {**PACKAGES, "judged": 2}, "the packages differ"), ("names", {**NAMES, "names": 3}, "the names asked differ")):
            with self.subTest(part):
                code, said = self.ends(**{part: value})
                self.assertEqual(code, 3, said)
                self.assertIn(says, said)

    def test_both_differing_ends_1(self) -> None:
        other = {"a rule": {"examined": 3, "findings": 2}}
        code, said = self.ends(failed=True, counts=other)
        self.assertEqual(code, 1, said)
        self.assertIn("the counts differ", said)
        self.assertEqual(self.ends(wrongly=True, packages={**PACKAGES, "judged": 2})[0], 1)


if __name__ == "__main__":
    unittest.main()
