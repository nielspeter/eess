"""The source roots of a project, each with its reason (ADR-026 clause 2; plan 0686, tasks 50 and 51).

An import means what the folders on `sys.path` make of it, and which folders those are is decided by
how the project is installed and how it is run, which no source file says. So the host derives them
from the project's own configuration and the runners' documented rules, and the engine takes them as
given; it reads no `pyproject.toml`, `setup.cfg`, `pytest.ini` or `tox.ini`. What is derived:

- **What installing the project puts on the path**: the project's and each uv workspace member's
  folder that its build backend's editable install names (`uv_build`'s `module-root`, `src` by
  default; hatchling's, setuptools', flit's, pdm's, poetry's and maturin's layouts). Where nothing
  installs the project (no build backend, and no workspace), its folder is the root, as `python -m`
  run there has it.
- **What pytest puts on the path**, in each run of it: its `pythonpath`, and in its default `prepend`
  import mode the first folder up without an `__init__.py` from each test file and `conftest.py` it
  collects (none in `importlib` mode).
- **The folders the caller names** (`script_dirs`): a folder scripts are run from cannot be told from a
  package by reading it.

A uv workspace's members are tested one at a time, each in a run of its own, so that one member's
`conftest.py` is never another's: what the runs share (`shared`) and what each run adds (`runs`) are
kept apart. Standard library only."""

from __future__ import annotations

import configparser
import fnmatch
import os
import re
import shlex
import tomllib
from collections.abc import Iterable, Iterator, Mapping, Sequence
from dataclasses import dataclass, field
from pathlib import Path, PurePosixPath
from typing import Any, Final, Literal

__all__ = ["BACKENDS", "Root", "Roots", "RootsNotRead", "Run", "roots"]


class RootsNotRead(ValueError):
    """The project's configuration does not say where its sources lie: a build backend whose layout
    eess-py does not read, or a file that does not parse. Never a guess in the roots' place."""


@dataclass(frozen=True)
class Root:
    """A folder on the path, relative to the project folder as `/`-separated parts (`.` for the folder
    itself), and why it is there."""

    path: str
    reason: str

    def request(self) -> dict[str, str]:
        """As a request carries it (`eess-py-root` of `eess-plan-1.schema.json`)."""
        return {"path": self.path, "reason": self.reason}


@dataclass(frozen=True)
class Run:
    """One run of pytest: the folder it is run from (`.` for the project's), the import mode, and the
    roots it puts on the path beside what is installed."""

    folder: str
    mode: str
    roots: tuple[Root, ...]


@dataclass(frozen=True)
class Roots:
    """What every run shares (what is installed, and the folders the caller names), and each run of
    pytest. `of(run)` is what one run's request carries; `together()` every root in one list, as one run
    of everything would put them."""

    shared: tuple[Root, ...]
    runs: tuple[Run, ...] = field(default_factory=tuple)

    def of(self, run: Run) -> list[Root]:
        return _unique([*self.shared, *run.roots])

    def together(self) -> list[Root]:
        return _unique([*self.shared, *(root for run in self.runs for root in run.roots)])


#: The build backends whose editable layout is read, by the module `build-backend` names.
BACKENDS: Final = (
    "uv_build",
    "hatchling.build",
    "setuptools.build_meta",
    "setuptools.build_meta:__legacy__",
    "flit_core.buildapi",
    "pdm.backend",
    "poetry.core.masonry.api",
    "maturin",
)

#: What pytest does not recurse into by default (`norecursedirs`), and the files it collects
#: (`python_files`), as pytest 9 has them.
NORECURSE: Final = ("*.egg", ".*", "_darcs", "build", "CVS", "dist", "node_modules", "venv", "{arch}")
PYTHON_FILES: Final = ("test_*.py", "*_test.py")
#: pytest's own configuration files, in the order it looks for them in each folder (pytest 9).
PYTEST_CONFIGS: Final = ("pytest.toml", ".pytest.toml", "pytest.ini", ".pytest.ini", "pyproject.toml", "tox.ini", "setup.cfg")


def roots(
    project: str | os.PathLike[str] = ".",
    script_dirs: Sequence[str] = (),
    runs: Literal["members", "together"] = "members",
) -> Roots:
    """The roots of the project in `project`, each with its reason.

    `script_dirs`: folders scripts are run from, relative to the project, as given. `runs`: how its
    tests are run; `"members"` (by default), one run of pytest from each uv workspace member, and one
    from the project folder for the tests no member holds; `"together"`, one run from the project
    folder, collecting everything. A run that collects nothing and adds nothing is left out."""
    folder = Path(project).resolve()
    shared: list[Root] = []
    members = _members(folder)
    for member in members:
        shared += _installed(folder, member)
    for given in script_dirs:
        if not (folder / given).is_dir():
            raise RootsNotRead(f"`script_dirs` names {given!r}, which is no folder of {folder}")
        shared.append(Root(_rel(folder, folder / given), "given: a folder scripts are run from (`script_dirs`)"))
    if _workspace(folder) is None and not _builds(folder):
        shared.insert(0, Root(".", "the project folder: nothing installs the project, so it runs from here (`python -m`)"))
    others = [m for m in members if m != "."]
    if runs == "together" or not others:
        made = [_run(folder, ".", [])]
    else:
        # The project folder's run holds what no member does, tests or not: it is kept, if empty.
        made = [_run(folder, ".", others, keep=True), *(_run(folder, m, []) for m in others)]
    return Roots(tuple(_unique(shared)), tuple(r for r in made if r is not None))


# ---- what is installed ---------------------------------------------------------------------------------------------


def _manifest(folder: Path) -> dict[str, Any]:
    path = folder / "pyproject.toml"
    if not path.is_file():
        return {}
    try:
        with path.open("rb") as file:
            return tomllib.load(file)
    except tomllib.TOMLDecodeError as error:
        raise RootsNotRead(f"{path} does not parse: {error}") from error


def _builds(folder: Path) -> bool:
    """Whether installing the project folder builds it: a build backend, or uv told it is a package."""
    manifest = _manifest(folder)
    package = manifest.get("tool", {}).get("uv", {}).get("package")
    if package is not None:
        return bool(package)
    return "build-system" in manifest or (folder / "setup.py").is_file()


def _workspace(folder: Path) -> Mapping[str, Any] | None:
    workspace = _manifest(folder).get("tool", {}).get("uv", {}).get("workspace")
    return workspace if isinstance(workspace, Mapping) else None


def _members(folder: Path) -> list[str]:
    """`.` where the project is installed, and each member `[tool.uv.workspace]` names (`members`,
    globs, less `exclude`), as uv finds them, in sorted order: a folder that holds no `pyproject.toml`
    is refused by name, as uv refuses it."""
    workspace = _workspace(folder)
    found = ["."] if _builds(folder) or workspace is None else []
    if workspace is None:
        return found
    excluded = {_rel(folder, p) for pattern in workspace.get("exclude", []) for p in _glob(folder, pattern)}
    for pattern in workspace.get("members", []):
        for path in _glob(folder, pattern):
            name = _rel(folder, path)
            if name in excluded or name in found:
                continue
            if not (path / "pyproject.toml").is_file():
                # As uv: a folder `members` matches is a member, and one with no manifest an error.
                raise RootsNotRead(f"the workspace member `{name}` holds no `pyproject.toml` (it matches `{pattern}`), which uv refuses too")
            found.append(name)
    return found


def _glob(folder: Path, pattern: str) -> list[Path]:
    return sorted(p for p in folder.glob(pattern) if p.is_dir() and not p.name.startswith("."))


def _installed(project: Path, member: str) -> list[Root]:
    """The folders the member's editable install puts on the path, by its build backend's layout."""
    folder = project / member
    if not _builds(folder):
        return []
    manifest = _manifest(folder)
    backend = str(manifest.get("build-system", {}).get("build-backend", ""))
    tool: Mapping[str, Any] = manifest.get("tool", {})
    name = _module_name(str(manifest.get("project", {}).get("name", folder.name)))
    where = f"`{member}/pyproject.toml`" if member != "." else "`pyproject.toml`"
    if not backend and (folder / "setup.py").is_file():
        backend = "setuptools.build_meta:__legacy__"
    if backend == "uv_build":
        built = tool.get("uv", {}).get("build-backend", {})
        module_root = str(built.get("module-root", "src"))
        return [_root(project, folder / module_root, f"{where}'s build backend, uv_build, installs `module-root` {module_root!r}"
                      + ("" if "module-root" in built else " (its default)"))]
    if backend == "hatchling.build":
        return _hatch(project, folder, tool.get("hatch", {}), name, where)
    if backend.startswith("setuptools.build_meta"):
        return _setuptools(project, folder, tool.get("setuptools", {}), where)
    if backend == "flit_core.buildapi":
        module = str(tool.get("flit", {}).get("module", {}).get("name", name))
        inside = (folder / "src" / module).exists() or (folder / "src" / f"{module}.py").exists()
        return [_root(project, folder / "src" if inside else folder, f"{where}'s build backend, flit_core, finds `{module}` "
                      + ("under `src`" if inside else "in the project's folder"))]
    if backend == "pdm.backend":
        given = tool.get("pdm", {}).get("build", {}).get("package-dir")
        package_dir = str(given) if given is not None else ("src" if (folder / "src").is_dir() else ".")
        return [_root(project, folder / package_dir, f"{where}'s build backend, pdm-backend, installs `package-dir` {package_dir!r}"
                      + ("" if given is not None else " (by the layout)"))]
    if backend == "poetry.core.masonry.api":
        packages = tool.get("poetry", {}).get("packages")
        if packages:
            froms = _unique_str(str(p.get("from", ".")) for p in packages if isinstance(p, Mapping))
            return [_root(project, folder / f, f"{where}'s build backend, poetry-core, includes packages from {f!r}") for f in froms]
        inside = (folder / "src" / name).is_dir()
        return [_root(project, folder / "src" if inside else folder, f"{where}'s build backend, poetry-core, finds `{name}` "
                      + ("under `src`" if inside else "in the project's folder"))]
    if backend == "maturin":
        source = str(tool.get("maturin", {}).get("python-source", "."))
        return [_root(project, folder / source, f"{where}'s build backend, maturin, installs `python-source` {source!r}")]
    raise RootsNotRead(
        f"{where} builds with {backend or 'no named backend'}, whose layout eess-py does not read (it reads "
        f"{', '.join(BACKENDS)}): name the folder its editable install puts on the path in `script_dirs`"
    )


def _hatch(project: Path, folder: Path, hatch: Mapping[str, Any], name: str, where: str) -> list[Root]:
    build = hatch.get("build", {})
    wheel = build.get("targets", {}).get("wheel", {})
    dirs = wheel.get("dev-mode-dirs", build.get("dev-mode-dirs"))
    if dirs is not None:
        return [_root(project, folder / str(d), f"{where}'s build backend, hatchling, names `dev-mode-dirs`") for d in dirs]
    packages = wheel.get("packages", build.get("packages"))
    if packages:
        parents = _unique_str(str(PurePosixPath(str(p)).parent) for p in packages)
        return [_root(project, folder / p, f"{where}'s build backend, hatchling, installs the folder above `packages`") for p in parents]
    inside = (folder / "src" / name).is_dir() or (folder / "src" / f"{name}.py").is_file()
    return [_root(project, folder / "src" if inside else folder, f"{where}'s build backend, hatchling, finds `{name}` "
                  + ("under `src`" if inside else "in the project's folder"))]


def _setuptools(project: Path, folder: Path, setuptools: Mapping[str, Any], where: str) -> list[Root]:
    package_dir = setuptools.get("package-dir", {})
    if isinstance(package_dir, Mapping) and "" in package_dir:
        return [_root(project, folder / str(package_dir[""]), f"{where}'s build backend, setuptools, maps the packages to `package-dir` {package_dir['']!r}")]
    find = setuptools.get("packages", {})
    if isinstance(find, Mapping) and "find" in find and "where" in find["find"]:
        return [_root(project, folder / str(w), f"{where}'s build backend, setuptools, finds packages `where` {w!r}") for w in find["find"]["where"]]
    inside = (folder / "src").is_dir()
    return [_root(project, folder / "src" if inside else folder, f"{where}'s build backend, setuptools, "
                  + ("finds a src layout" if inside else "finds a flat layout"))]


def _module_name(project_name: str) -> str:
    return re.sub(r"[-_.]+", "_", project_name).lower()


# ---- what pytest puts on the path ----------------------------------------------------------------------------------


@dataclass(frozen=True)
class _Config:
    values: Mapping[str, Any]
    folder: Path
    file: Path | None = None

    def get(self, key: str) -> Any:
        return self.values.get(key)

    def paths(self, key: str) -> list[str]:
        value = self.values.get(key)
        if value is None:
            return []
        return shlex.split(value) if isinstance(value, str) else [str(v) for v in value]

    def lines(self, key: str, default: Sequence[str]) -> list[str]:
        value = self.values.get(key)
        if value is None:
            return list(default)
        return value.split() if isinstance(value, str) else [str(v) for v in value]


def _ini(path: Path, section: str) -> dict[str, str] | None:
    parser = configparser.ConfigParser(interpolation=None)
    try:
        parser.read(path, encoding="utf-8")
    except configparser.Error as error:
        raise RootsNotRead(f"{path} does not parse: {error}") from error
    return dict(parser[section]) if parser.has_section(section) else None


def _config_in(path: Path) -> dict[str, Any] | None:
    """pytest's configuration in one of its files, or `None` where the file holds none."""
    name = path.name
    if name in ("pytest.toml", ".pytest.toml"):
        with path.open("rb") as file:
            table = tomllib.load(file)
        found = table.get("pytest", table.get("tool", {}).get("pytest"))
        return dict(found) if isinstance(found, Mapping) else {}
    if name in ("pytest.ini", ".pytest.ini"):
        return _ini(path, "pytest") or {}
    if name == "pyproject.toml":
        tool = _manifest(path.parent).get("tool", {}).get("pytest")
        if not isinstance(tool, Mapping):
            return None
        ini = tool.get("ini_options")
        if isinstance(ini, Mapping):
            return dict(ini)
        return {k: v for k, v in tool.items() if k != "ini_options"} or None
    if name == "tox.ini":
        return _ini(path, "pytest")
    return _ini(path, "tool:pytest")


def _locate(run: Path, project: Path) -> _Config:
    """pytest's configuration for a run from `run`: the first of its files, folder by folder upward, that
    holds one, up to the project folder; else the run's folder, or the first folder with a
    `pyproject.toml`, as its rootdir (pytest's `locate_config`)."""
    first_pyproject: Path | None = None
    for base in (run, *run.parents):
        for name in PYTEST_CONFIGS:
            path = base / name
            if path.is_file():
                if name == "pyproject.toml" and first_pyproject is None:
                    first_pyproject = base
                found = _config_in(path)
                if found is not None:
                    return _Config(found, base, path)
        if base == project:
            break
    return _Config({}, first_pyproject or run)


def _option(config: _Config, name: str) -> list[str]:
    """Each value of the command-line option `name` that `addopts` gives (`--name=v` or `--name v`)."""
    args = config.paths("addopts")
    found: list[str] = []
    for at, arg in enumerate(args):
        if arg.startswith(f"{name}="):
            found.append(arg.split("=", 1)[1])
        elif arg == name and at + 1 < len(args):
            found.append(args[at + 1])
    return found


def _mode(config: _Config) -> str:
    return (_option(config, "--import-mode") or ["prepend"])[-1]


def _skipped(folder: Path, patterns: Sequence[str]) -> bool:
    return (
        folder.name == "__pycache__"
        or any(fnmatch.fnmatch(folder.name, p) for p in patterns)
        or (folder / "pyvenv.cfg").is_file()
        or (folder / "conda-meta" / "history").is_file()
    )


def _collected(project: Path, starts: Sequence[Path], config: _Config) -> Iterator[Path]:
    """The test files and `conftest.py` files pytest collects from `starts`, in its order (folders by
    name), less what `addopts` tells it to `--ignore` or `--ignore-glob`."""
    norecurse = config.lines("norecursedirs", NORECURSE)
    files = config.lines("python_files", PYTHON_FILES)
    ignored = {Path(os.path.normpath(config.folder / p)) for p in _option(config, "--ignore")}
    globs = [str(config.folder / g) for g in _option(config, "--ignore-glob")]

    def left_out(entry: Path) -> bool:
        return entry in ignored or any(fnmatch.fnmatch(str(entry), g) for g in globs)

    def walk(folder: Path) -> Iterator[Path]:
        try:
            entries = sorted((e for e in folder.iterdir() if not left_out(e)), key=lambda e: (e.is_dir(), e.name))
        except OSError:
            return
        for entry in entries:
            if entry.is_file() and (entry.name == "conftest.py" or any(fnmatch.fnmatch(entry.name, p) for p in files)):
                yield entry
        for entry in entries:
            if entry.is_dir() and not entry.is_symlink() and not _skipped(entry, norecurse):
                yield from walk(entry)

    for start in starts:
        if start.is_file():
            yield start
        elif start.is_dir():
            yield from walk(start)


def _basedir(file: Path) -> Path:
    """The folder pytest's prepend mode puts first on the path to import `file`: the one above its
    topmost package, or its own where it is in none (`resolve_package_path`)."""
    package: Path | None = None
    for parent in file.parents:
        if not (parent / "__init__.py").is_file() or not parent.name.isidentifier():
            break
        package = parent
    return package.parent if package is not None else file.parent


def _run(project: Path, folder: str, members: Sequence[str], keep: bool = False) -> Run | None:
    """The run of pytest from `folder`; `members`: the folders of the members run on their own, which a
    run from the project's folder does not collect. `None` where it collects and adds nothing, unless
    `keep`."""
    run = project / folder
    config = _locate(run, project)
    where = _rel(project, config.file) if config.file is not None else None
    roots = [
        _root(project, config.folder / p, f"pytest's `pythonpath` in `{where}`")
        for p in config.paths("pythonpath")
    ]
    starts = [config.folder / p for p in config.paths("testpaths")] or [run]
    skip = [project / m for m in members]
    # The `conftest.py` of each folder from the rootdir down to where collecting starts, which pytest
    # loads before it collects (its `confcutdir` is the rootdir).
    above = [
        parent / "conftest.py"
        for start in starts
        for parent in reversed(start.parents)
        if parent.is_relative_to(config.folder) and (parent / "conftest.py").is_file()
    ]
    collected = [f for f in [*above, *_collected(project, starts, config)] if not any(f.is_relative_to(m) for m in skip)]
    mode = _mode(config)
    if mode in ("prepend", "append"):
        for file in collected:
            base = _basedir(file)
            roots.append(_root(project, base, f"pytest's {mode} rule, run from `{folder}`: the first folder up from `{_rel(project, file)}` without `__init__.py`"))
    if not collected and not roots and not keep:
        return None
    return Run(folder, mode, tuple(_unique(roots)))


# ---- paths ---------------------------------------------------------------------------------------------------------


def _rel(project: Path, path: Path) -> str:
    rel = os.path.relpath(path, project)
    return PurePosixPath(*Path(rel).parts).as_posix() if rel != "." else "."


def _root(project: Path, path: Path, reason: str) -> Root:
    return Root(_rel(project, Path(os.path.normpath(path))), reason)


def _unique(roots: Iterable[Root]) -> list[Root]:
    seen: set[str] = set()
    out: list[Root] = []
    for root in roots:
        if root.path not in seen:
            seen.add(root.path)
            out.append(root)
    return out


def _unique_str(values: Iterable[str]) -> list[str]:
    return list(dict.fromkeys(values))
