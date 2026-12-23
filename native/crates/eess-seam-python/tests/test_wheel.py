"""The platform's eess-binding wheel, as installed (plan 0686, task 46): the loader is the package,
the library its extension `eess_binding._native`, and the wheel, the library and
`packages/binding/package.json` say one version. Run from the repository with the wheel installed
(never the source folder on the path):

    python native/crates/eess-seam-python/tests/test_wheel.py
"""

import ast
import importlib.metadata
import json
import pathlib
import unittest

import eess_binding

REPO = pathlib.Path(__file__).resolve().parents[4]
SOURCE = REPO / "native/crates/eess-seam-python/python"


def platform_of(target: str) -> str:
    """A Rust target as napi names its platform package, as `build.mjs` and core's tests read it."""
    arch, _, os_, *abi = target.split("-")
    cpu = {"x86_64": "x64", "aarch64": "arm64"}.get(arch, arch)
    return f"darwin-{cpu}" if os_ == "darwin" else f"{os_}-{cpu}" + (f"-{abi[0]}" if abi else "")


class InstalledWheel(unittest.TestCase):
    def test_the_package_is_the_installed_one_with_its_library(self) -> None:
        here = pathlib.Path(eess_binding.__file__).resolve()
        self.assertNotIn(SOURCE, here.parents, "the source folder, not the installed wheel, was imported")
        self.assertTrue(eess_binding.available, eess_binding.why)
        self.assertIsNone(eess_binding.why)
        files = [str(f) for f in importlib.metadata.files("eess-binding") or []]
        self.assertTrue(any(f.startswith("eess_binding/_native.") and f.endswith((".so", ".pyd")) for f in files), files)

    def test_the_wheel_ships_the_binding_packages_licence_and_notices(self) -> None:
        files = {f.name: f for f in importlib.metadata.files("eess-binding") or [] if "licenses" in f.parts}
        self.assertEqual(sorted(files), ["LICENSE", "THIRD-PARTY-NOTICES.md"])
        for name, file in files.items():
            self.assertEqual(pathlib.Path(str(file.locate())).read_bytes(), (REPO / "packages/binding" / name).read_bytes(), name)

    def test_the_wheel_the_library_and_the_package_say_one_version(self) -> None:
        package = json.loads((REPO / "packages/binding/package.json").read_text(encoding="utf-8"))["version"]
        # A preview build (`wheels.py --preview`) adds its commit as a local segment, to all three alike.
        installed = importlib.metadata.version("eess-binding")
        self.assertEqual(installed.partition("+")[0], package)
        self.assertEqual(json.loads(eess_binding.version())["binding"], installed)

    def test_the_platforms_are_the_binding_packages_napi_targets(self) -> None:
        targets = json.loads((REPO / "packages/binding/package.json").read_text(encoding="utf-8"))["napi"]["targets"]
        self.assertEqual(list(eess_binding.PLATFORMS), [platform_of(t) for t in targets])
        self.assertIn(eess_binding.here(), eess_binding.PLATFORMS, "a platform wheel installed where none is claimed")

    def test_the_extension_has_what_its_stub_says(self) -> None:
        stub = pathlib.Path(eess_binding.__file__).with_name("_native.pyi")
        said = {node.name: node for node in ast.parse(stub.read_text(encoding="utf-8")).body if isinstance(node, (ast.FunctionDef, ast.ClassDef))}
        # Both ways: a function of the library with no line in the stub is one that no type checker knows.
        self.assertEqual(sorted(said), sorted(name for name in dir(eess_binding._native) if not name.startswith("_")))
        for node in said.values():
            if isinstance(node, ast.ClassDef):
                for member in node.body:
                    if isinstance(member, ast.FunctionDef):
                        self.assertTrue(hasattr(getattr(eess_binding._native, node.name), member.name), f"{node.name}.{member.name}")

    def test_a_request_is_judged_and_an_engine_keeps_its_pool(self) -> None:
        # The library answers, by its own reason: a plan format it does not read, never the loader's.
        said = eess_binding.parse(eess_binding.judge(json.dumps({"version": "eess-plan/0"})))
        self.assertEqual(said["declined"], "plan-version-not-read", said)
        self.assertEqual(eess_binding.Engine(threads=1).threads, 1)
        with self.assertRaises(ValueError):
            eess_binding.Engine(threads=0)


if __name__ == "__main__":
    unittest.main()
