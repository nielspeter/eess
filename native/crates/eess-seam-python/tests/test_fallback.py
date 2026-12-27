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
import platform
import sysconfig
import unittest

import eess_binding

REPO = pathlib.Path(__file__).resolve().parents[4]
NAMES = (
    "judge",
    "Engine().judge",
    "judge_async",
    "Engine().judge_async",
    "Engine().judge_with",
    "Engine().judge_texts",
    "Engine().judge_texts_with",
)


class Fallback(unittest.TestCase):
    def test_the_wheel_holds_the_loader_alone_at_the_binding_packages_version(self) -> None:
        package = json.loads((REPO / "packages/binding/package.json").read_text(encoding="utf-8"))["version"]
        self.assertEqual(importlib.metadata.version("eess-binding").partition("+")[0], package)
        files = sorted(str(f) for f in importlib.metadata.files("eess-binding") or [] if not str(f).startswith("eess_binding-"))
        self.assertEqual([f for f in files if not f.endswith(".pyc")], ["eess_binding/__init__.py", "eess_binding/py.typed"])
        self.assertFalse(eess_binding.available)
        licences = [f for f in importlib.metadata.files("eess-binding") or [] if "licenses" in f.parts]
        self.assertEqual([f.name for f in licences], ["LICENSE"])
        self.assertEqual(pathlib.Path(str(licences[0].locate())).read_bytes(), (REPO / "packages/binding/LICENSE").read_bytes())

    def test_every_request_is_refused_by_name_naming_the_platform_and_the_claimed(self) -> None:
        why = eess_binding.why
        assert why is not None
        self.assertTrue(why.startswith((f"{eess_binding.here()}: ", f"{eess_binding.here()}, ")), why)
        for platform in eess_binding.PLATFORMS:
            self.assertIn(platform, why)
        request = json.dumps({"version": "eess-plan/1", "dialect": "eess-md", "op": "judge"})
        answers = [
            eess_binding.judge(request),
            eess_binding.Engine().judge(request),
            asyncio.run(eess_binding.judge_async(request)),
            asyncio.run(eess_binding.Engine(threads=2).judge_async(request)),
            # No function is called where nothing judges.
            eess_binding.Engine().judge_with(request, self.fail),
            eess_binding.Engine().judge_texts(request, [""]),
            eess_binding.Engine().judge_texts_with(request, [""], self.fail),
        ]
        for name, answer in zip(NAMES, answers, strict=True):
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
        # Installed first, the fallback stays until it is reinstalled: a plain install of the same
        # version is a no-op (the devops review of tasks 46 to 49), so the remedy says how.
        self.assertEqual(
            eess_binding.not_loaded(None, "darwin-arm64", installed="1.0.3"),
            "darwin-arm64: the eess-binding installed has no library (its py3-none-any wheel), though the release "
            f"ships one for {shipped}, this platform among them: install it again, "
            "`pip install --force-reinstall eess-binding==1.0.3` (or `uv pip install --reinstall eess-binding==1.0.3`)",
        )
        broken = eess_binding.not_loaded(ImportError("libc.so.6: version `GLIBC_2.99' not found"), "linux-x64-gnu")
        self.assertEqual(broken, "linux-x64-gnu: eess-binding's library did not load (libc.so.6: version `GLIBC_2.99' not found)")

    def test_an_interpreter_no_library_is_shipped_for_is_named_whatever_the_platform(self) -> None:
        # abi3 wheels install only on CPython with the GIL: on a free-threaded CPython or PyPy, pip and uv
        # choose this wheel on every platform, and reinstalling cannot help.
        shipped = ", ".join(eess_binding.PLATFORMS)
        for at in ("linux-x64-gnu", "linux-x64-musl"):
            self.assertEqual(
                eess_binding.not_loaded(None, at, "free-threaded CPython 3.14.8", "1.0.3"),
                f"{at}, free-threaded CPython 3.14.8: the release ships no library for this interpreter, only "
                f"for CPython 3.12 to 3.15 with the GIL, on {shipped}: run the rules with one of those",
            )
        said = eess_binding.unsupported()
        if sysconfig.get_config_var("Py_GIL_DISABLED"):
            self.assertEqual(said, f"free-threaded CPython {platform.python_version()}")
            self.assertIn("free-threaded CPython", eess_binding.why or "")
        else:
            self.assertIsNone(said)


if __name__ == "__main__":
    unittest.main()
