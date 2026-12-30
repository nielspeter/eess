"""eess-py as installed (plan 0686, tasks 48 and 82): the version of its `package.json`, and the range of `eess` that asks for,
so that a package has one version in npm's registry and PyPI's and an upgrade does in the one what it does in the other. The
`eess` it stands on pins the engine it was built with (`packages/binding/package.json`)."""

from __future__ import annotations

import importlib.metadata
import json
import pathlib
import re

import eess_py

REPO = pathlib.Path(__file__).resolve().parents[3]


def version_of(folder: str) -> str:
    version: str = json.loads((REPO / "packages" / folder / "package.json").read_text(encoding="utf-8"))["version"]
    return version


def test_the_installed_version_is_the_package_jsons() -> None:
    assert importlib.metadata.version("eess-py") == version_of("py")


def test_it_takes_the_kernels_versions_npm_does_and_the_kernel_pins_its_engine() -> None:
    # A dialect names no engine: the kernel brings the one it was built with (the review of task 82's part a, finding 8).
    requires = importlib.metadata.requires("eess-py") or []
    asked = json.loads((REPO / "packages/py/package.json").read_text(encoding="utf-8"))["dependencies"]
    assert asked == {"@nielspeter/eess": f"^{version_of('core')}"}
    major = int(version_of("core").split(".")[0])
    assert [r for r in requires if "extra ==" not in r] == [f"eess<{major + 1},>={version_of('core')}"]
    assert importlib.metadata.version("eess") == version_of("core")
    assert importlib.metadata.requires("eess") == [f"eess-binding=={version_of('binding')}"]


def test_no_link_of_a_pypi_page_is_the_repositorys_own() -> None:
    for name in ("eess-py", "eess-binding"):
        page = str(importlib.metadata.metadata(name).json["description"])
        links = re.findall(r"\]\(([^)]+)\)", page)
        assert links and [link for link in links if not link.startswith("https://")] == [], name


def test_the_package_is_typed_and_exports_its_generated_builder() -> None:
    from eess_py import _builder, _roots

    assert (pathlib.Path(eess_py.__file__).parent / "py.typed").is_file()
    assert eess_py.__all__ == [
        *_builder.__all__, "ArchConfigError", "ArchRuleError", "ArchWarning", "Argument", "Call", "CannotJudge", "Condition",
        "DeclarationContradicted", "EngineFault", "EnvironmentNotRead", "Finding", "Function", "Parameter", "Predicate", "Receipt",
        "Refused", "RootsNotRead", "SilentExclusion", "rules_of", "rules_test",
    ]
    assert {"project", "functions", "modules", "files", "modules_named", "stdlib", "third_party"} <= set(eess_py.__all__)
    assert all(getattr(eess_py, name) is getattr(_builder, name) for name in _builder.__all__)
    assert eess_py.RootsNotRead is _roots.RootsNotRead
