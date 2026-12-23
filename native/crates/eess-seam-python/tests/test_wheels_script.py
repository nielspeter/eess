"""`wheels.py`'s own checks (the devops review of tasks 46 to 49): the wheel is loaded and its stamp
checked wherever it was built for the machine building it, `--target` given or not, as CI always
gives one; each wheel holds its files and nothing else, no bytecode cache among them; and it ships
the binding package's licence files as they are, copied in for the build and never linked. Needs no wheel:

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
        def wheel(folder: str, *names: str, licences: dict[str, bytes] | None = None) -> pathlib.Path:
            made = pathlib.Path(folder) / "eess_binding-1.0.0-py3-none-any.whl"
            shipped = licences if licences is not None else {n: (wheels.BINDING / n).read_bytes() for n in wheels.LICENCES["platform"]}
            with zipfile.ZipFile(made, "w") as written:
                for name in [*names, "eess_binding-1.0.0.dist-info/RECORD"]:
                    written.writestr(name, "")
                for name, text in shipped.items():
                    written.writestr(f"eess_binding-1.0.0.dist-info/licenses/{name}", text)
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

    def test_a_wheel_ships_the_binding_packages_licence_files_as_they_are(self) -> None:
        # maturin alone, with no licence beside its pyproject.toml, builds a wheel with none.
        licence = (wheels.BINDING / "LICENSE").read_bytes()
        with tempfile.TemporaryDirectory() as folder:
            made = pathlib.Path(folder) / "eess_binding-1.0.0-py3-none-any.whl"
            for licences, said in [
                ({}, ["no licenses/LICENSE", "no licenses/THIRD-PARTY-NOTICES.md"]),
                ({"LICENSE": licence}, ["no licenses/THIRD-PARTY-NOTICES.md"]),
                ({"LICENSE": b"MIT", "THIRD-PARTY-NOTICES.md": b"stale"},
                 ["licenses/LICENSE is not packages/binding's", "licenses/THIRD-PARTY-NOTICES.md is not packages/binding's"]),
            ]:
                with zipfile.ZipFile(made, "w") as written:
                    for name in ("eess_binding/__init__.py", "eess_binding/py.typed", "eess_binding/_native.pyi", "eess_binding/_native.abi3.so"):
                        written.writestr(name, "")
                    for name, text in licences.items():
                        written.writestr(f"eess_binding-1.0.0.dist-info/licenses/{name}", text)
                self.assertEqual(wheels.unexpected(made, "platform"), said)

    def test_the_licence_files_are_copied_for_the_build_and_taken_out_after(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            at = pathlib.Path(folder)
            with wheels.licences_in(at, "platform"):
                self.assertEqual(sorted(p.name for p in at.iterdir()), ["LICENSE", "THIRD-PARTY-NOTICES.md"])
                self.assertFalse((at / "LICENSE").is_symlink())
            self.assertEqual(list(at.iterdir()), [])

    def test_a_preview_build_is_named_by_its_commit_and_ordered_by_its_time(self) -> None:
        # A rebuilt wheel of one version is kept from uv's cache (the customer re-check of tasks 97, 56 and 57).
        self.assertEqual(wheels.label_of(1766040000, "06dbded7", None), "1766040000.g06dbded7")
        self.assertEqual(wheels.label_of(1766040000, "06dbded7", 1766050000), "1766040000.g06dbded7.dirty1766050000")
        label = wheels.preview_label()
        self.assertRegex(label, r"^[0-9]+\.g[0-9a-f]{8}(\.dirty[0-9]+)?$")

    def test_a_preview_wheel_is_restamped_whole(self) -> None:
        import base64
        import hashlib

        with tempfile.TemporaryDirectory() as folder:
            made = pathlib.Path(folder) / "eess_py-1.0.0-py3-none-any.whl"
            with zipfile.ZipFile(made, "w") as written:
                written.writestr("eess_py/__init__.py", "x = 1\n")
                written.writestr("eess_py-1.0.0.dist-info/METADATA",
                                 "Metadata-Version: 2.4\nName: eess-py\nVersion: 1.0.0\n"
                                 "Requires-Dist: eess-binding==1.0.3\nRequires-Dist: eess<2,>=1.0.3\nRequires-Dist: eess-other\n")
                written.writestr("eess_py-1.0.0.dist-info/RECORD", "stale\n")
            stamped = wheels.restamped(made, "12.gabcdef01", {"eess-binding": "1.0.3+12.gabcdef01", "eess": "1.0.4+12.gabcdef01"})
            self.assertEqual(stamped.name, "eess_py-1.0.0+12.gabcdef01-py3-none-any.whl")
            self.assertFalse(made.exists())
            with zipfile.ZipFile(stamped) as opened:
                names = opened.namelist()
                self.assertEqual(sorted(names), ["eess_py-1.0.0+12.gabcdef01.dist-info/METADATA",
                                                 "eess_py-1.0.0+12.gabcdef01.dist-info/RECORD", "eess_py/__init__.py"])
                metadata = opened.read("eess_py-1.0.0+12.gabcdef01.dist-info/METADATA").decode()
                self.assertIn("\nVersion: 1.0.0+12.gabcdef01\n", metadata)
                # Exactly that build, whatever a release takes: a preview is never mixed with another's.
                self.assertIn("\nRequires-Dist: eess-binding==1.0.3+12.gabcdef01\nRequires-Dist: eess==1.0.4+12.gabcdef01\nRequires-Dist: eess-other\n",
                              metadata)
                record = opened.read("eess_py-1.0.0+12.gabcdef01.dist-info/RECORD").decode().splitlines()
                for name in names:
                    if name.endswith("/RECORD"):
                        self.assertIn(f"{name},,", record)
                        continue
                    data = opened.read(name)
                    digest = base64.urlsafe_b64encode(hashlib.sha256(data).digest()).rstrip(b"=").decode()
                    self.assertIn(f"{name},sha256={digest},{len(data)}", record)
            # What the wheel does not ask for is refused, never left as it was.
            with self.assertRaises(SystemExit):
                wheels.restamped(stamped, "13.gabcdef02", {"eess-binding": "1.0.3+13.gabcdef02"})

    def test_a_range_takes_the_versions_npms_does(self) -> None:
        for asked, version, held in [("==1.0.4", "1.0.4", True), ("==1.0.4", "1.0.5", False), (">=1.0.4,<2", "1.0.4", True),
                                     (">=1.0.4,<2", "1.10.0", True), (">=1.0.4,<2", "1.0.3", False), (">=1.0.4,<2", "2.0.0", False),
                                     (">=0.3.1,<0.4", "0.4.0", False), ("", "1.0.4", False), (">=1.0.4", "1.0.4", False)]:
            self.assertEqual(wheels.takes(asked, version), held, (asked, version))

    def test_a_package_that_takes_another_version_than_this_build_makes_is_refused_before_it_is_built(self) -> None:
        # eess-py stands on eess, so it is built after it, and against the version of it that this build made.
        self.assertEqual([p.relative_to(wheels.REPO).as_posix() for p in wheels.PACKAGES], ["packages/core/python", "packages/py"])
        binding = wheels.the_version()
        with tempfile.TemporaryDirectory() as folder:
            for package, built in ((1, {"eess-binding": binding, "eess": "0.0.1"}), (1, {"eess-binding": binding}), (0, {"eess-binding": "0.0.1"}), (0, {})):
                with self.assertRaises(SystemExit):
                    wheels.py_wheel(wheels.PACKAGES[package], built, pathlib.Path(folder), None)
            self.assertEqual(list(pathlib.Path(folder).iterdir()), [])


if __name__ == "__main__":
    unittest.main()
