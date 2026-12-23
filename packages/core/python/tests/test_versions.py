"""What stands on what (plan 0686, task 82; the review of its part a, finding 8): two dialects of different releases install
together, an upgrade of one or of both ends on the newest engine, and a mix an installer leaves is refused by name when it is
imported. Installed for real, by pip and by uv, from wheels that hold each manifest's own words and no code but the check."""

from __future__ import annotations

import base64
import hashlib
import importlib.metadata
import pathlib
import re
import shutil
import subprocess
import sys
import tomllib
import zipfile
from collections.abc import Callable

import pytest

from eess import ArchConfigError, _versions

PACKAGES = pathlib.Path(__file__).resolve().parents[3]
CHECK = pathlib.Path(_versions.__file__).read_text(encoding="utf-8").replace("from eess._refusals", "from eess._versions_test")
REFUSAL = "class ArchConfigError(Exception):\n    def __init__(self, message, **_): super().__init__(message)\n"


def asked(folder: str) -> list[str]:
    """What a manifest of the repository asks for."""
    said: list[str] = tomllib.loads((PACKAGES / folder / "pyproject.toml").read_text(encoding="utf-8"))["project"]["dependencies"]
    return said


def released(requirement: str, version: str) -> str:
    """The same requirement as the next release writes it: a pin on it, and a range from it."""
    major = int(version.split(".")[0])
    return re.sub(r"==.*|>=.*", lambda m: f"=={version}" if m[0].startswith("==") else f">={version},<{major + 1}", requirement)


KERNEL, DIALECT = asked("core/python"), asked("py")


def wheel(index: pathlib.Path, name: str, version: str, requires: list[str]) -> None:
    """A stand-in for one of the family: its metadata, and the check, as `eess` and each dialect make it."""
    module = name.replace("-", "_")
    info = f"{module}-{version}.dist-info"
    files = {
        f"{module}/__init__.py": "" if name == "eess-binding" else (
            "from eess._versions import fits\nfits('eess', on='eess-binding')\n" if name == "eess" else f"from eess._versions import fits\nfits({name!r})\n"),
        f"{info}/METADATA": f"Metadata-Version: 2.1\nName: {name}\nVersion: {version}\n" + "".join(f"Requires-Dist: {r}\n" for r in requires),
        f"{info}/WHEEL": "Wheel-Version: 1.0\nGenerator: eess\nRoot-Is-Purelib: true\nTag: py3-none-any\n",
    }
    if name == "eess":
        files |= {"eess/_versions.py": CHECK, "eess/_versions_test.py": REFUSAL}
    record = [f"{path},sha256={base64.urlsafe_b64encode(hashlib.sha256(text.encode()).digest()).rstrip(b'=').decode()},{len(text.encode())}"
              for path, text in files.items()]
    with zipfile.ZipFile(index / f"{module}-{version}-py3-none-any.whl", "w") as out:
        for path, text in files.items():
            out.writestr(path, text)
        out.writestr(f"{info}/RECORD", "\n".join([*record, f"{info}/RECORD,,"]) + "\n")


def release(index: pathlib.Path, engine: str, **dialects: str) -> None:
    """A release of the engine and its kernel, and of the dialects named, each with its version."""
    wheel(index, "eess-binding", engine, [])
    wheel(index, "eess", engine, [released(r, engine) for r in KERNEL])
    for name, version in dialects.items():
        wheel(index, name.replace("_", "-"), version, [released(r, engine) for r in DIALECT])


class Environment:
    """A virtual environment and the index it installs from, asked by one installer."""

    def __init__(self, folder: pathlib.Path, installer: str) -> None:
        self.index, self.python = folder / "index", folder / "venv/bin/python"
        self.index.mkdir()
        self.pip = [str(self.python), "-m", "pip", "install", "--no-index"] if installer == "pip" else [
            "uv", "pip", "install", "--no-index", "--offline", "--cache-dir", str(folder / "cache"), "--python", str(self.python)]
        subprocess.run([sys.executable, "-m", "venv", *([] if installer == "pip" else ["--without-pip"]), str(folder / "venv")], check=True)

    def install(self, *packages: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run([*self.pip, "--find-links", str(self.index), *packages], capture_output=True, text=True)

    def versions(self) -> dict[str, str]:
        code = "import importlib.metadata as m; print(*(f'{d.name}={d.version}' for d in m.distributions() if d.name.startswith('eess')))"
        said = subprocess.run([str(self.python), "-I", "-c", code], capture_output=True, text=True, check=True).stdout
        return dict(sorted(one.split("=") for one in said.split()))

    def imported(self, module: str) -> str:
        """The last line an import of `module` says, nothing where it is imported."""
        return subprocess.run([str(self.python), "-I", "-c", f"import {module}"], capture_output=True, text=True).stderr.strip().rpartition("\n")[2]


@pytest.fixture(params=["pip", "uv"])
def environment(request: pytest.FixtureRequest, tmp_path: pathlib.Path) -> Environment:
    if request.param == "uv":
        assert shutil.which("uv"), "uv is not installed: `pip install uv`"
    return Environment(tmp_path, request.param)


@pytest.mark.parametrize("asked_for", [["eess-py"], ["eess-py", "eess-md"]], ids=["one", "both"])
def test_an_upgrade_ends_on_the_newest_engine_with_two_dialects_of_different_releases(environment: Environment, asked_for: list[str]) -> None:
    release(environment.index, "1.0.4", eess_py="1.0.0", eess_md="1.0.4")
    assert environment.install("eess-py", "eess-md").returncode == 0
    # An engine change that eess-py is released with, and eess-md, whose range takes it, is not.
    release(environment.index, "1.0.5", eess_py="1.0.1")
    ran = environment.install("-U", *asked_for)
    assert ran.returncode == 0 and "incompatible" not in ran.stdout + ran.stderr, ran.stderr
    assert environment.versions() == {"eess": "1.0.5", "eess-binding": "1.0.5", "eess-md": "1.0.4", "eess-py": "1.0.1"}
    assert (environment.imported("eess_py"), environment.imported("eess_md")) == ("", "")


def test_a_break_of_the_kernel_leaves_no_mix_that_runs(environment: Environment) -> None:
    release(environment.index, "1.0.4", eess_py="1.0.0", eess_md="1.0.4")
    environment.install("eess-py", "eess-md")
    release(environment.index, "2.0.0", eess_py="2.0.0", eess_md="2.0.0")
    # One of the two alone: pip leaves the other beside a kernel it does not take, says so and exits 0; uv does too.
    environment.install("-U", "eess-py")
    assert environment.versions() == {"eess": "2.0.0", "eess-binding": "2.0.0", "eess-md": "1.0.4", "eess-py": "2.0.0"}
    assert environment.imported("eess_py") == ""
    said = environment.imported("eess_md")
    assert "eess-md 1.0.4 stands on eess " in said and "eess 2.0.0 is installed" in said and "pip install -U eess-md eess" in said, said
    # Both, as the refusal says to.
    environment.install("-U", "eess-md", "eess")
    assert environment.versions() == {"eess": "2.0.0", "eess-binding": "2.0.0", "eess-md": "2.0.0", "eess-py": "2.0.0"}
    assert environment.imported("eess_md") == ""


def test_an_engine_beside_a_kernel_that_pins_another_is_refused(environment: Environment) -> None:
    release(environment.index, "1.0.4", eess_py="1.0.0")
    environment.install("eess-py")
    release(environment.index, "1.0.5")
    environment.install("-U", "eess-binding")
    assert environment.versions()["eess-binding"] == "1.0.5"
    said = environment.imported("eess_py")
    assert "eess 1.0.4 stands on eess-binding ==1.0.4, and eess-binding 1.0.5 is installed" in said, said


@pytest.mark.parametrize(("requires", "there", "fits"), [
    ("eess>=1.0.4,<2", "1.0.4", True), ("eess<2,>=1.0.4", "1.10.0", True), ("eess>=1.0.4,<2", "1.0.3", False), ("eess>=1.0.4,<2", "2.0.0", False),
    ("eess<2,>=1.0.4", "2.0.0+1.gabc", False), ("eess==1.0.4+1.gabc", "1.0.4+1.gabc", True), ("eess==1.0.4+1.gabc", "1.0.4+2.gdef", False),
    ("eess==1.0.4+1.gabc", "1.0.4", False), ("eess", "9.0.0", True), ("eess-binding==1.0.4", "9.0.0", True),
    ("eess>=1.0.4,<2; extra == 'test'", "2.0.0", False),
    # A form no manifest of the family writes is not read, so it is not taken as met.
    ("eess~=1.0.4", "1.0.4", False), ("eess>=1.0.4rc1", "1.0.4", False), ("eess!=1.0.4", "1.0.5", False),
])
def test_what_a_dialect_asks_for_is_read_as_pip_reads_it(monkeypatch: pytest.MonkeyPatch, requires: str, there: str, fits: bool) -> None:
    class Asked:
        version = "1.0.0"

    setattr(Asked, "requires", [requires])  # noqa: B010 - the class's own name for what the test is given
    monkeypatch.setattr(importlib.metadata, "distribution", lambda name: Asked)
    monkeypatch.setattr(importlib.metadata, "version", lambda name: there)
    ask: Callable[[], None] = lambda: _versions.fits("eess-md")
    if fits:
        ask()
        return
    with pytest.raises(ArchConfigError, match="eess-md 1.0.0 stands on eess ") as raised:
        ask()
    assert raised.value.reason == "versions-do-not-fit" and raised.value.subject == "eess-md"


def test_a_copy_with_no_metadata_was_resolved_by_nobody_and_is_not_asked() -> None:
    _versions.fits("eess-nowhere")
    _versions.fits("eess", on="eess-nowhere")
