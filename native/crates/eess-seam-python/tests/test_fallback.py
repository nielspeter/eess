"""eess-binding's `py3-none-any` wheel, installed alone (plan 0686, task 47): every request is refused
by "no-binary-for-this-platform", naming the platform found and the platforms the release ships;
nothing answers in the library's place (ADR-025 clause 5). Run with that wheel installed, and no
other eess-binding:

    python native/crates/eess-seam-python/tests/test_fallback.py
"""

import asyncio
import importlib.metadata
import json
import pathlib
import unittest

import eess_binding

REPO = pathlib.Path(__file__).resolve().parents[4]
NAMES = ("judge", "Engine().judge", "judge_async", "Engine().judge_async")


class Fallback(unittest.TestCase):
    def test_the_wheel_holds_the_loader_alone_at_the_binding_packages_version(self) -> None:
        package = json.loads((REPO / "packages/binding/package.json").read_text(encoding="utf-8"))["version"]
        self.assertEqual(importlib.metadata.version("eess-binding"), package)
        files = sorted(str(f) for f in importlib.metadata.files("eess-binding") or [] if not str(f).startswith("eess_binding-"))
        self.assertEqual([f for f in files if not f.endswith(".pyc")], ["eess_binding/__init__.py", "eess_binding/py.typed"])
        self.assertFalse(eess_binding.available)

    def test_every_request_is_refused_by_name_naming_the_platform_and_the_claimed(self) -> None:
        why = eess_binding.why
        assert why is not None
        self.assertTrue(why.startswith(f"{eess_binding.here()}: "), why)
        for platform in eess_binding.PLATFORMS:
            self.assertIn(platform, why)
        request = json.dumps({"version": "eess-plan/1", "dialect": "eess-md", "op": "judge"})
        answers = [
            eess_binding.judge(request),
            eess_binding.Engine().judge(request),
            asyncio.run(eess_binding.judge_async(request)),
            asyncio.run(eess_binding.Engine(threads=2).judge_async(request)),
        ]
        for name, answer in zip(NAMES, answers):
            self.assertEqual(json.loads(answer), {"declined": "no-binary-for-this-platform", "detail": why}, name)
        with self.assertRaises(eess_binding.Declined) as raised:
            eess_binding.Predicates([1, 0, 0, 3], 3)
        self.assertEqual((raised.exception.reason, raised.exception.detail), ("no-binary-for-this-platform", why))
        said = json.loads(eess_binding.version())
        self.assertEqual((said["binding"], said["reads"], said["unwinds"]), (None, [], False))
        eess_binding.Engine().clear()

    def test_the_words_for_a_platform_shipped_and_one_not(self) -> None:
        shipped = ", ".join(eess_binding.PLATFORMS)
        self.assertEqual(
            eess_binding.not_loaded(None, "linux-x64-musl"),
            f"linux-x64-musl: the release ships no library for this platform, only for {shipped}",
        )
        claimed = eess_binding.not_loaded(None, "darwin-arm64")
        self.assertTrue(claimed.startswith("darwin-arm64: the eess-binding installed has no library (its py3-none-any wheel)"), claimed)
        self.assertIn(shipped, claimed)
        broken = eess_binding.not_loaded(ImportError("libc.so.6: version `GLIBC_2.99' not found"), "linux-x64-gnu")
        self.assertEqual(broken, "linux-x64-gnu: eess-binding's library did not load (libc.so.6: version `GLIBC_2.99' not found)")


if __name__ == "__main__":
    unittest.main()
