"""`wheels.py`'s own checks (the devops review of tasks 46 to 49): the wheel is loaded and its stamp
checked wherever it was built for the machine building it, `--target` given or not, as CI always
gives one; and each wheel holds its files and nothing else, no bytecode cache among them. Needs no wheel:

    python native/crates/eess-seam-python/tests/test_wheels_script.py
"""

import importlib.util
import pathlib
import tempfile
import unittest
import zipfile

HERE = pathlib.Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("wheels", HERE / "wheels.py")
assert spec is not None and spec.loader is not None
wheels = importlib.util.module_from_spec(spec)
spec.loader.exec_module(wheels)


class Wheels(unittest.TestCase):
    def test_a_wheel_for_this_machine_is_loaded_with_a_target_or_without(self) -> None:
        host = "x86_64-unknown-linux-gnu"
        self.assertTrue(wheels.loaded_here(None, host))
        self.assertTrue(wheels.loaded_here(host, host))
        self.assertFalse(wheels.loaded_here("aarch64-unknown-linux-gnu", host))

    def test_the_host_is_rustcs(self) -> None:
        host = wheels.host_target()
        self.assertRegex(host, r"^[a-z0-9_]+-[a-z0-9_]+-[a-z0-9_]+")

    def test_a_wheel_holds_its_files_and_no_bytecode(self) -> None:
        def wheel(folder: str, *names: str) -> pathlib.Path:
            made = pathlib.Path(folder) / "eess_binding-1.0.0-py3-none-any.whl"
            with zipfile.ZipFile(made, "w") as written:
                for name in [*names, "eess_binding-1.0.0.dist-info/RECORD"]:
                    written.writestr(name, "")
            return made

        loader = ("eess_binding/__init__.py", "eess_binding/py.typed")
        platform = (*loader, "eess_binding/_native.pyi", "eess_binding/_native.abi3.so")
        with tempfile.TemporaryDirectory() as folder:
            self.assertEqual(wheels.unexpected(wheel(folder, *platform), "platform"), [])
            self.assertEqual(wheels.unexpected(wheel(folder, *loader), "fallback"), [])
            cache = "eess_binding/__pycache__/__init__.cpython-314.pyc"
            self.assertEqual(wheels.unexpected(wheel(folder, *platform, cache), "platform"), [cache])
            self.assertEqual(wheels.unexpected(wheel(folder, *platform), "fallback"),
                             ["eess_binding/_native", "eess_binding/_native.pyi"])
            self.assertEqual(wheels.unexpected(wheel(folder, *loader), "platform"),
                             ["no eess_binding/_native", "no eess_binding/_native.pyi"])
            with self.assertRaises(SystemExit):
                wheels.holds_only(wheel(folder, *loader, cache), "fallback")


if __name__ == "__main__":
    unittest.main()
