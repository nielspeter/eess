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
                                     (">=0.3.1,<0.4", "0.4.0", False), ("", "1.0.4", False), (">=1.0.4", "1.0.4", True),
                                     (">=1.0.4", "3.0.0", True), (">=1.0.4", "1.0.3", False), ("~=1.0.4", "1.0.4", False)]:
            self.assertEqual(wheels.takes(asked, version), held, (asked, version))

    def test_a_package_that_takes_another_version_than_this_build_makes_is_refused_before_it_is_built(self) -> None:
        # A dialect stands on eess, so it is built after it, and against the version of it that this build made;
        # eess-crossvalidate after the two dialects it binds.
        packages = [p.relative_to(wheels.REPO).as_posix() for p in wheels.PACKAGES]
        self.assertEqual(packages, ["packages/core/python", "packages/md/python", "packages/gherkin/python", "packages/mermaid/python",
                                    "packages/py", "packages/crossvalidate/python"])
        self.assertEqual(sorted(packages), sorted(p.parent.relative_to(wheels.REPO).as_posix() for p in wheels.REPO.glob("packages/**/pyproject.toml")
                                                  if "node_modules" not in p.parts and "tests" not in p.parts))
        binding = wheels.the_version()
        py, crossvalidate = packages.index("packages/py"), packages.index("packages/crossvalidate/python")
        with tempfile.TemporaryDirectory() as folder:
            for package, built in ((py, {"eess-binding": binding, "eess": "0.0.1"}), (py, {"eess-binding": binding}), (0, {"eess-binding": "0.0.1"}), (0, {}),
                                   (crossvalidate, {"eess": "1.99.0", "eess-md": "1.99.0"}), (crossvalidate, {"eess": "1.99.0", "eess-md": "1.99.0", "eess-gherkin": "0.9.0"})):
                with self.assertRaises(SystemExit):
                    wheels.py_wheel(wheels.PACKAGES[package], built, pathlib.Path(folder), None)
            self.assertEqual(list(pathlib.Path(folder).iterdir()), [])

    def test_a_package_whose_manifest_says_another_version_than_its_package_json_is_refused(self) -> None:
        for folder in wheels.PACKAGES:
            self.assertEqual(wheels.said_by(folder)["version"], wheels.json.loads(
                ((folder.parent if folder.name == "python" else folder) / "package.json").read_text(encoding="utf-8"))["version"])
        with tempfile.TemporaryDirectory() as folder:
            at = pathlib.Path(folder) / "packages/md/python"
            at.mkdir(parents=True)
            (at / "pyproject.toml").write_text('[project]\nname = "eess-md"\nversion = "1.0.5"\ndependencies = []\n', encoding="utf-8")
            (at.parent / "package.json").write_text('{"version": "1.0.4"}', encoding="utf-8")
            repo, wheels.REPO = wheels.REPO, pathlib.Path(folder)
            try:
                with self.assertRaises(SystemExit):
                    wheels.said_by(at)
                (at.parent / "package.json").write_text('{"version": "1.0.5"}', encoding="utf-8")
                self.assertEqual(wheels.said_by(at)["name"], "eess-md")
            finally:
                wheels.REPO = repo

    def test_a_release_is_every_wheel_stamped_as_its_manifest_says_and_no_other_file(self) -> None:
        version = wheels.the_version()
        wanted = wheels.release_wheels(version)
        targets = wheels.json.loads((wheels.BINDING / "package.json").read_text(encoding="utf-8"))["napi"]["targets"]
        self.assertEqual(len(wanted), len(targets) + 1 + len(wheels.PACKAGES))
        self.assertEqual(sorted({name for name, _ in wanted.values()}),
                         ["eess", "eess-binding", "eess-crossvalidate", "eess-gherkin", "eess-md", "eess-mermaid", "eess-py"])

        def wheel(folder: pathlib.Path, name: str, version: str | None = None, asks: list[str] | None = None, named: str | None = None,
                  page: str = "\nWhat PyPI shows of it.\n\nRequires-Dist: eess==9\n") -> None:
            distribution, manifest = wanted[name]
            file, stamp = name.split("-")[0], name.split("-")[1]
            requires = asks if asks is not None else sorted(manifest)
            with zipfile.ZipFile(folder / name, "w") as written:
                written.writestr(f"{file}-{stamp}.dist-info/METADATA", "".join(
                    [f"Metadata-Version: 2.4\nName: {named or distribution}\nVersion: {version or stamp}\n",
                     *(f"Requires-Dist: {r}\n" for r in requires), "Requires-Dist: pytest>=9; extra == 'test'\n", page]))

        with tempfile.TemporaryDirectory() as made:
            folder = pathlib.Path(made)
            self.assertEqual(wheels.release_problems(folder / "gone", version), [f"no {name}" for name in sorted(wanted)])
            for name in wanted:
                wheel(folder, name)
            self.assertEqual(wheels.release_problems(folder, version), [])
            kernel = next(name for name, (distribution, _) in wanted.items() if distribution == "eess")
            dialect = next(name for name, (distribution, _) in wanted.items() if distribution == "eess-py")
            fallback = f"eess_binding-{version}-py3-none-any.whl"
            # A wheel a preview build stamped, under a release's name; one that pins as a preview does; one that is another's.
            wheel(folder, kernel, version=f"{kernel.split('-')[1]}+1.gabcdef01")
            wheel(folder, dialect, asks=["eess==1.0.4+1.gabcdef01"])
            wheel(folder, fallback, named="eess-other")
            (folder / fallback.replace(version, f"{version}+1.gabcdef01")).write_bytes(b"")
            (folder / "eess-1.0.4.tar.gz").write_bytes(b"")
            (folder / next(name for name in wanted if "-abi3-" in name)).unlink()
            problems = wheels.release_problems(folder, version)
            self.assertEqual(len(problems), 6, problems)
            for page in ("", "\n", "\n\n  \n"):
                wheel(folder, kernel, page=page)
                self.assertIn(f"{kernel} has no page", "\n".join(wheels.release_problems(folder, version)))
            for page in ("\n**In the making, and not on PyPI yet.**\n", "\nIt is not yet on\nPyPI.\n"):
                wheel(folder, kernel, page=page)
                self.assertIn(f"{kernel}'s page says it is not on PyPI", "\n".join(wheels.release_problems(folder, version)))
            wheel(folder, kernel, page="\nOn PyPI from its first release; not a word of when.\n")
            self.assertNotIn("page", "\n".join(wheels.release_problems(folder, version)))
            said = "\n".join(problems)
            for part in ("-abi3-", "eess-1.0.4.tar.gz is no wheel of this release", f"+1.gabcdef01-py3-none-any.whl is no wheel of this release",
                         f"{kernel} says version", f"{dialect} asks for ['eess==1.0.4+1.gabcdef01']", f"{fallback} is named ['eess-other']"):
                self.assertIn(part, said)
            self.assertTrue(problems[0].startswith("no eess_binding-") and "-abi3-" in problems[0], problems[0])

    def test_what_a_wheel_asks_of_the_family_is_read_by_the_parts_of_its_range(self) -> None:
        self.assertEqual(sorted(wheels.asks_of(["eess>=1.0.4,<2", "eess-md<2,>=1.0.4", "eess-binding==1.0.4", "eess-gherkin (>=1.0.0)",
                                                 "pytest>=9; extra == 'test'", "eessi>=1", "jsonschema"])),
                         ["eess-binding==1.0.4", "eess-gherkin>=1.0.0", "eess-md<2", "eess-md>=1.0.4", "eess<2", "eess>=1.0.4"])


if __name__ == "__main__":
    unittest.main()
