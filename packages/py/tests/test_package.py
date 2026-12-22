"""eess-py as installed (plan 0686, tasks 48 and 82): the version of its `package.json`, and an exact pin on
the `eess` of `packages/core/package.json` and the `eess-binding` of `packages/binding/package.json`, so that a package
has one version in npm's registry and PyPI's, and eess-py the runtime and the library it was built against."""

from __future__ import annotations

import importlib.metadata
import json
import pathlib

import eess_py

REPO = pathlib.Path(__file__).resolve().parents[3]


def version_of(folder: str) -> str:
    version: str = json.loads((REPO / "packages" / folder / "package.json").read_text(encoding="utf-8"))["version"]
    return version


def test_the_installed_version_is_the_package_jsons() -> None:
    assert importlib.metadata.version("eess-py") == version_of("py")


def test_it_pins_what_it_stands_on_of_this_release_exactly() -> None:
    requires = importlib.metadata.requires("eess-py") or []
    assert {r for r in requires if "extra ==" not in r} == {f"eess=={version_of('core')}", f"eess-binding=={version_of('binding')}"}
    assert importlib.metadata.version("eess") == version_of("core")
    assert importlib.metadata.requires("eess") == [f"eess-binding=={version_of('binding')}"]


def test_the_package_is_typed_and_exports_its_generated_builder() -> None:
    from eess_py import _builder, _roots

    assert (pathlib.Path(eess_py.__file__).parent / "py.typed").is_file()
    assert eess_py.__all__ == [
        *_builder.__all__, "ArchConfigError", "ArchRuleError", "ArchWarning", "DeclarationContradicted", "EngineFault",
        "EnvironmentNotRead", "Finding", "Receipt", "Refused", "RootsNotRead", "Terminals", "rules_of",
    ]
    assert {"project", "functions", "modules", "files", "modules_named", "stdlib", "third_party"} <= set(eess_py.__all__)
    assert all(getattr(eess_py, name) is getattr(_builder, name) for name in _builder.__all__)
    assert eess_py.RootsNotRead is _roots.RootsNotRead
