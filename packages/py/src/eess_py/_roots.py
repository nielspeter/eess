"""The source roots of a project, each with its reason (ADR-026 clause 2; plan 0686, tasks 50 and 51).

An import means what the folders on `sys.path` make of it, and which folders those are is decided by
how the project is installed and how it is run, which no source file says. So the host derives them
from the project's own configuration and the runners' documented rules, and the engine takes them as
given; it reads no `pyproject.toml`, `setup.cfg`, `pytest.ini` or `tox.ini`. What is derived:

- **What installing the project puts on the path**: the project's, each uv workspace member's and each
  editable `[tool.uv.sources]` path's folder that its build backend's editable install names
  (`uv_build`'s `module-root`, `src` by default; hatchling's, setuptools', flit's, pdm's, poetry's and
  maturin's layouts). Where setuptools installs a finder instead of a folder, no folder is derived for
  a mapped `package-dir`, and the project folder stands in for the finder of a flat layout. Where
  nothing installs the project (no build backend, and no workspace), its folder is the root, as
  `python -m` run there has it.
- **What pytest puts on the path**, in each run of it: its `pythonpath`, and in its `prepend` (or
  `append`) import mode the first folder up without an `__init__.py` from each test file and
  `conftest.py` it collects; none in `importlib` mode.
- **The folders the caller names** (`script_dirs`): a folder scripts are run from cannot be told from a
  package by reading it.

How a uv workspace of more than one member runs its tests is the caller's to say (`runs=`), as a script
folder is: no file shows how CI runs pytest, and inferring it passed forbidden imports twice (the reviews
of tasks 50 and 51). Left out, it is refused by name, the refusal saying what the files suggest; given,
it is refused only where the files prove pytest cannot run so. What the runs share (`shared`) and what
each adds (`runs`) are kept apart.

What a file cannot show is not derived, and a reason never claims it: `PYTEST_ADDOPTS` and arguments
given to pytest on a command line, `PYTHONPATH`, a `conftest.py`'s own `sys.path` edits and
`collect_ignore`, and `consider_namespace_packages`. Anything this reads that it cannot read is refused
by name (`RootsNotRead`), never skipped. Standard library only."""

from __future__ import annotations

import configparser
import fnmatch
import glob
import os
import re
import shlex
import stat
import time
import tomllib
from collections.abc import Iterable, Iterator, Mapping, Sequence
from contextlib import contextmanager
from contextvars import ContextVar
from dataclasses import dataclass, field
from pathlib import Path, PurePosixPath
from typing import Any, Final, Literal

from eess import ArchConfigError
from eess.internal import refusing

__all__ = ["BACKENDS", "Read", "Root", "Roots", "RootsNotRead", "Run", "recording", "roots"]

__tracebackhide__ = refusing


class RootsNotRead(ArchConfigError, ValueError):
    """The project's configuration does not say where its sources lie, or the caller has not said how its
    tests run: a build backend whose layout eess-py does not read, a `setup.py`, a file that does not
    read or parse, a configuration of pytest above the project, or a workspace's `runs` not given, or
    given as pytest cannot run. Never a guess in the roots' place: a refusal by name, `roots-not-read`."""

    reason = "roots-not-read"


@dataclass(frozen=True)
class Root:
    """A folder on the path, relative to the project folder as `/`-separated parts (`.` for the folder
    itself), and why it is there: what a run's note says of it is the reason up to its first `: `, and a finding says it
    whole. `remedy`: what the project's author does so that it is not, where something here derives it from what the author
    can say otherwise and doing it stops no test from being collected (a file pytest would collect that is no test, pytest's
    `pythonpath`, `script_dirs`); none for what installing the project gives, for a folder a `conftest.py` puts on the path,
    or for one `testpaths` names. A finding that turns on which root comes first says it (bug 1081), for no option of a rule
    file takes a root away. A folder that is a root for two reasons has both, and what undoes each. One the walk leaves out
    by its marker (a hidden one) is read only while it is a root, so its remedy done, no rule judges its files (bug 1127)."""

    path: str
    reason: str
    remedy: str | None = None

    def request(self) -> dict[str, str]:
        """As a request carries it (`eess-py-root` of `eess-plan-1.schema.json`)."""
        said = {"path": self.path, "reason": self.reason}
        return said if self.remedy is None else {**said, "remedy": self.remedy}


@dataclass(frozen=True)
class Run:
    """One run of pytest: the folder it is run from (`.` for the project's), why it is a run of its own,
    the import mode, and the roots it puts on the path beside what is installed."""

    folder: str
    reason: str
    mode: str
    roots: tuple[Root, ...]


@dataclass(frozen=True)
class Roots:
    """What every run shares (what is installed, and the folders the caller names), and each run of
    pytest; a rule's request carries both, and the engine judges each file with the roots of its own
    run (plan 0686, task 97). `of(run)` is one run's roots; `together()` every root in one list, as one
    run of everything would put them. `said` is how the caller said a workspace's tests run (`runs=`),
    where it had to, and `contradicts` what of the project's configuration says otherwise, which the
    receipt carries beside a green. `install` is the command that installs every package of the project,
    where one is known: a uv workspace's, whose plain `uv sync` installs its root alone."""

    shared: tuple[Root, ...]
    runs: tuple[Run, ...] = field(default_factory=tuple)
    said: Literal["members", "together"] | None = None
    contradicts: str | None = None
    install: str | None = None

    def of(self, run: Run) -> list[Root]:
        return _unique([*self.shared, *run.roots])

    def together(self) -> list[Root]:
        return _unique([*self.shared, *(root for run in self.runs for root in run.roots)])


#: The build backends whose editable layout is read, by the module `build-backend` names.
BACKENDS: Final = (
    "uv_build",
    "hatchling.build",
    "setuptools.build_meta",
    "flit_core.buildapi",
    "pdm.backend",
    "poetry.core.masonry.api",
    "maturin",
)

#: What installs every member of a uv workspace, with what each may ask for.
SYNC: Final = "uv sync --all-packages --all-extras"

#: What pytest does not recurse into by default (`norecursedirs`), and the files it collects
#: (`python_files`), as pytest 9 has them.
NORECURSE: Final = ("*.egg", ".*", "_darcs", "build", "CVS", "dist", "node_modules", "venv", "{arch}")
PYTHON_FILES: Final = ("test_*.py", "*_test.py")
#: pytest's own configuration files, in the order it looks for them in each folder (pytest 9).
PYTEST_CONFIGS: Final = ("pytest.toml", ".pytest.toml", "pytest.ini", ".pytest.ini", "pyproject.toml", "tox.ini", "setup.cfg")


def roots(
    project: str | os.PathLike[str] = ".",
    script_dirs: Sequence[str] = (),
    runs: Literal["members", "together"] | None = None,
) -> Roots:
    """The roots of the project in `project`, each with its reason.

    `script_dirs`: folders scripts are run from, relative to the project, as given. `runs`: how a uv
    workspace of more than one member runs its tests, which it must say: `"members"`, one run of pytest
    from each member, and the project folder's for what no member holds; `"together"`, one run from the
    project folder. A project with one member, or no workspace, needs none."""
    folder = Path(project).resolve()
    shared: list[Root] = []
    members = _members(folder)
    for installed in _installed_projects(folder, members):
        shared += _installed(folder, installed)
    for given in script_dirs:
        if not _is_dir(folder / given):
            raise RootsNotRead(f"`script_dirs` names {given!r}, which is no folder of {folder}")
        shared.append(Root(_rel(folder, folder / given), "named in `script_dirs`: a folder scripts are run from",
                           "take it out of `script_dirs`, where no script is run from it"))
    if _workspace(folder) is None and not _builds(folder):
        shared.insert(0, Root(".", "the project folder: nothing installs the project, so it runs from here (`python -m`)"))
    others = [m for m in members if m != "."]
    said: Literal["members", "together"] | None = None
    contradicts: str | None = None
    if len(others) <= 1:
        made = [_run(folder, ".", [], "the project's tests: one run of pytest from its folder")]
    else:
        mode, why, contradicts = _decide(folder, others, runs)
        said = "together" if mode == "together" else "members"
        if mode == "together":
            made = [_run(folder, ".", [], why)]
        else:
            made = [
                _run(folder, ".", others, f"what no member holds, run from the project folder; {why}", keep=True),
                *(_run(folder, m, [], f"`{m}`'s tests, a run of their own: {why}") for m in others),
            ]
    install = None if _workspace(folder) is None else SYNC
    return Roots(tuple(_unique(shared)), tuple(r for r in made if r is not None), said, contradicts, install)


# ---- what a derivation read (bug 0797) -----------------------------------------------------------------------------


#: How a derivation asked of a path, in the kernel's words (`eess_kernel::door::Seen`): what it names, links followed;
#: the path itself; a folder's entries.
FOLLOW: Final = "follow"
UNFOLLOWED: Final = "unfollowed"
LISTED: Final = "listed"


def stamp(path: str | os.PathLike[str], how: str = FOLLOW) -> list[Any] | None:
    """`path`'s stamp as the kernel takes it (`eess_kernel::stamp::Stamp`), asked as `how` says, in the kernel's
    `derived` words: its kind, length, times of modification and of change each `[seconds, nanoseconds]`, inode and
    device as decimal strings (the last three none off POSIX, as there); `None` where nothing can be stat'd there."""
    try:
        status = os.lstat(path) if how == UNFOLLOWED else os.stat(path)
    except (OSError, ValueError):
        return None
    mode = status.st_mode
    if stat.S_ISLNK(mode):
        kind = "link"
    elif stat.S_ISDIR(mode):
        kind = "folder"
    elif stat.S_ISREG(mode):
        kind = "file"
    else:
        kind = "other"
    modified = list(divmod(status.st_mtime_ns, 1_000_000_000))
    if os.name == "posix":
        changed = list(divmod(status.st_ctime_ns, 1_000_000_000))
        inode, device = status.st_ino, status.st_dev
    else:
        changed, inode, device = [0, 0], 0, 0
    return [kind, status.st_size, modified, changed, str(inode), str(device)]


@dataclass
class Read:
    """What one derivation saw, for the engine to judge by the family's rule for a read (bugs 0797 and 0832): when it
    began, and each path it read, probed or listed with the stamp it took of it, absent ones too (one made later changes
    what is derived). The engine compares each stamp with the disk as it is, the racily-clean rule included, so a path
    changed after the derivation began never vouches for it, and keeps nothing: what the host did not stamp is never
    taken as unchanged. A path stamped twice differently within one derivation was read while it changed (`torn`). A
    derivation that read what no stamp of its own bounds (a `**` glob that crossed a link, which `glob.iglob` follows
    and the stamps do not) is never held (`unbounded`; bug 0832)."""

    at: float = field(default_factory=time.time)
    seen: dict[tuple[str, str], list[Any] | None] = field(default_factory=dict)
    torn: bool = False
    unbounded: bool = False

    def saw(self, path: str | os.PathLike[str], how: str = FOLLOW) -> list[Any] | None:
        """Stamps `path`, asked as `how` says, and keeps the first stamp of it: answers the stamp taken now."""
        taken = stamp(path, how)
        key = (os.fspath(path), how)
        if key not in self.seen:
            self.seen[key] = taken
        elif self.seen[key] != taken:
            self.torn = True
        return taken

    def request(self) -> dict[str, Any]:
        """`derived` as a request carries it (the kernel's `eess-derived`)."""
        return {"at": self.at, "torn": self.torn, "seen": [[path, how, taken] for (path, how), taken in sorted(self.seen.items())]}


_READ: ContextVar[Read | None] = ContextVar("eess_py_roots_read", default=None)
#: The folders one derivation listed, for that derivation alone: each is listed once, whichever run of pytest asks.
_LISTED: ContextVar[dict[Path, list[Path]] | None] = ContextVar("eess_py_roots_listed", default=None)


@contextmanager
def recording(read: Read) -> Iterator[Read]:
    """Records into `read` what the derivations made within read of the disk."""
    token, listed = _READ.set(read), _LISTED.set({})
    try:
        yield read
    finally:
        _LISTED.reset(listed)
        _READ.reset(token)


def _saw(path: Path, how: str = FOLLOW) -> list[Any] | None:
    """`path`'s stamp, taken before it is read and kept by the read being recorded, if one is."""
    read = _READ.get()
    return read.saw(path, how) if read is not None else stamp(path, how)


def _read(path: Path) -> Path:
    """`path`, a file about to be read: stamped first."""
    _saw(path)
    return path


def _is_file(path: Path) -> bool:
    taken = _saw(path)
    return taken is not None and taken[0] == "file"


def _is_dir(path: Path) -> bool:
    taken = _saw(path)
    return taken is not None and taken[0] == "folder"


def _exists(path: Path) -> bool:
    return _saw(path) is not None


def _iterdir(folder: Path) -> list[Path]:
    """`folder`'s entries, the folder stamped before it is listed: listed once in the derivation being recorded."""
    listed = _LISTED.get()
    if listed is not None and folder in listed:
        return listed[folder]
    _saw(folder, LISTED)
    entries = list(folder.iterdir())
    if listed is not None:
        listed[folder] = entries
    return entries


def _entry(entry: Path) -> tuple[bool, bool, bool]:
    """What an entry of a listed folder is: a file, a folder (each with links followed), a link. A link is stamped
    itself and through to what it names, and told by that stamp: its folder's listing does not move when only its target
    does (the enforcement review of #399, its re-check's N3). Any other entry is told by its folder's listing, which moves
    when it is replaced by one of another kind."""
    try:
        own = os.lstat(entry)
    except OSError:
        return False, False, False
    if not stat.S_ISLNK(own.st_mode):
        return stat.S_ISREG(own.st_mode), stat.S_ISDIR(own.st_mode), False
    _saw(entry, UNFOLLOWED)
    target = _saw(entry)
    return target is not None and target[0] == "file", target is not None and target[0] == "folder", True


def _globbed(base: Path, pattern: str, follows_links: bool = False) -> None:
    """Stamps for the read being recorded what a glob of `pattern` from `base` reads, for the globs `Path.glob` and
    `glob.iglob` answer (a `**`, and pytest's `testpaths`): each folder whose entries a wildcard part matches against,
    every folder one `**` reaches (no link followed), and each path a plain part names. A glob that follows links
    (`follows_links`: `glob.iglob`'s `**`, unlike `Path.glob`'s) and meets a link to a folder under a `**` reads what
    these stamps do not bound: the read is then `unbounded`, and never held."""
    read = _READ.get()
    if read is None:
        return
    frontier = [base]
    for part in PurePosixPath(pattern).parts:
        reached: list[Path] = []
        for folder in frontier:
            if part == "**":
                below = [folder]
                while below:
                    at = below.pop()
                    reached.append(at)
                    try:
                        entries = _iterdir(at)
                    except OSError:
                        continue
                    told = [(entry, *_entry(entry)) for entry in entries]
                    below += [entry for entry, _, is_dir, is_link in told if is_dir and not is_link]
                    if follows_links and any(is_dir and is_link for _, _, is_dir, is_link in told):
                        read.unbounded = True
            elif any(c in part for c in "*?["):
                try:
                    entries = _iterdir(folder)
                except OSError:
                    continue
                reached += [entry for entry in entries if fnmatch.fnmatchcase(entry.name, part) and _is_dir(entry)]
            else:
                reached.append(_read(folder / part))
        frontier = reached


# ---- reading files -------------------------------------------------------------------------------------------------


def _toml(path: Path) -> dict[str, Any]:
    try:
        with _read(path).open("rb") as file:
            return tomllib.load(file)
    except (OSError, UnicodeDecodeError, tomllib.TOMLDecodeError) as error:
        raise RootsNotRead(f"{path} does not read: {error}") from None


def _parsed(path: Path) -> configparser.ConfigParser:
    parser = configparser.ConfigParser(interpolation=None)
    try:
        with _read(path).open(encoding="utf-8") as file:
            parser.read_file(file)
    except (OSError, UnicodeDecodeError, configparser.Error) as error:
        raise RootsNotRead(f"{path} does not read: {error}") from None
    return parser


def _ini(path: Path, section: str) -> dict[str, str] | None:
    parser = _parsed(path)
    return dict(parser[section]) if parser.has_section(section) else None


def _manifest(folder: Path) -> dict[str, Any]:
    path = folder / "pyproject.toml"
    return _toml(path) if _is_file(path) else {}


# ---- what is installed ---------------------------------------------------------------------------------------------


def _builds(folder: Path) -> bool:
    """Whether installing the project folder builds it: a build backend, or uv told it is a package."""
    manifest = _manifest(folder)
    package = manifest.get("tool", {}).get("uv", {}).get("package")
    if package is not None:
        return bool(package)
    return "build-system" in manifest or _is_file(folder / "setup.py")


def _workspace(folder: Path) -> Mapping[str, Any] | None:
    uv = _manifest(folder).get("tool", {}).get("uv", {})
    if "workspace" not in uv:
        return None
    workspace = uv["workspace"]
    where = folder / "pyproject.toml"
    if not isinstance(workspace, Mapping):
        raise RootsNotRead(f"{where}: `[tool.uv] workspace` is not a table, which uv refuses too")
    for key in ("members", "exclude"):
        value = workspace.get(key, [])
        if not isinstance(value, list) or not all(isinstance(v, str) for v in value):
            raise RootsNotRead(f"{where}: `[tool.uv.workspace] {key}` is not a list of globs, which uv refuses too")
    return workspace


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
            if not _is_file(path / "pyproject.toml"):
                # As uv: a folder `members` matches is a member, and one with no manifest an error.
                raise RootsNotRead(f"the workspace member `{name}` holds no `pyproject.toml` (it matches `{pattern}`), which uv refuses too")
            found.append(name)
    return found


def _listed(folder: Path, pattern: str) -> list[Path]:
    """`folder`'s entries for the workspace glob `pattern`: one it cannot list is refused by name, never passed over
    (`Path.glob` passed it over, and the member under it with it: the enforcement review of #399)."""
    try:
        return _iterdir(folder)
    except OSError as error:
        raise RootsNotRead(f"the workspace glob `{pattern}` reaches {folder}, which does not list: {error}") from None


def _glob(folder: Path, pattern: str) -> list[Path]:
    if os.path.isabs(pattern) or ".." in PurePosixPath(pattern).parts:
        raise RootsNotRead(f"the workspace glob `{pattern}` leaves the project folder")
    parts = PurePosixPath(pattern).parts
    if not parts or any("**" in part for part in parts):
        _globbed(folder, pattern)
        matched: Iterable[Path] = folder.glob(pattern)
    else:
        # Part by part, as pathlib's glob matches on POSIX (`fnmatchcase`, a wildcard part entering folders only), but
        # through the derivation's listings, so a folder many patterns pass through is listed once (bug 0797).
        found = [folder]
        for part in parts:
            if any(wild in part for wild in "*?["):
                found = [entry for at in found if _is_dir(at) for entry in _listed(at, pattern) if fnmatch.fnmatchcase(entry.name, part)]
            else:
                found = [at / part for at in found]
        matched = found
    return sorted(p for p in matched if _is_dir(p) and not p.name.startswith("."))


def _installed_projects(project: Path, members: Sequence[str]) -> list[str]:
    """The members, and each folder in the project that the project's or a member's `[tool.uv.sources]`
    installs as an editable path (`path`, `editable = true`), which uv installs as it installs a member."""
    found = list(members)
    for member in _unique_str([".", *members]):
        sources = _manifest(project / member).get("tool", {}).get("uv", {}).get("sources", {})
        if not isinstance(sources, Mapping):
            continue
        for source in sources.values():
            entries = source if isinstance(source, list) else [source]
            for entry in entries:
                if isinstance(entry, Mapping) and isinstance(entry.get("path"), str) and entry.get("editable") is True:
                    target = Path(os.path.normpath(project / member / entry["path"]))
                    if _is_dir(target) and target.is_relative_to(project):
                        name = _rel(project, target)
                        if name not in found:
                            found.append(name)
    return found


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
    if not backend and _is_file(folder / "setup.py"):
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
        inside = _exists(folder / "src" / module) or _exists(folder / "src" / f"{module}.py")
        return [_root(project, folder / "src" if inside else folder, f"{where}'s build backend, flit_core, finds `{module}` "
                      + ("under `src`" if inside else "in the project's folder"))]
    if backend == "pdm.backend":
        given = tool.get("pdm", {}).get("build", {}).get("package-dir")
        package_dir = str(given) if given is not None else ("src" if _is_dir(folder / "src") else ".")
        return [_root(project, folder / package_dir, f"{where}'s build backend, pdm-backend, installs `package-dir` {package_dir!r}"
                      + ("" if given is not None else " (by the layout)"))]
    if backend == "poetry.core.masonry.api":
        packages = tool.get("poetry", {}).get("packages")
        if packages:
            froms = _unique_str(str(p.get("from", ".")) for p in packages if isinstance(p, Mapping))
            return [_root(project, folder / f, f"{where}'s build backend, poetry-core, includes packages from {f!r}") for f in froms]
        inside = _is_dir(folder / "src" / name)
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
    sources = wheel.get("sources", build.get("sources"))
    if sources is not None:
        if isinstance(sources, list):
            prefixes = [str(s) for s in sources]
        elif isinstance(sources, Mapping) and all(v == "" for v in sources.values()):
            prefixes = [str(k) for k in sources]
        else:
            raise RootsNotRead(f"{where}: hatchling's `sources` renames folders in a way eess-py does not read; name the folder in `script_dirs`")
        return [_root(project, folder / p, f"{where}'s build backend, hatchling, strips the prefix `sources` names") for p in prefixes]
    if wheel.get("only-include", build.get("only-include")) is not None:
        raise RootsNotRead(f"{where}: hatchling's `only-include` without `sources` names no folder eess-py can read as installed; name it in `script_dirs`")
    packages = wheel.get("packages", build.get("packages"))
    if packages:
        parents = _unique_str(str(PurePosixPath(str(p)).parent) for p in packages)
        return [_root(project, folder / p, f"{where}'s build backend, hatchling, installs the folder above `packages`") for p in parents]
    inside = _is_dir(folder / "src" / name) or _is_file(folder / "src" / f"{name}.py")
    return [_root(project, folder / "src" if inside else folder, f"{where}'s build backend, hatchling, finds `{name}` "
                  + ("under `src`" if inside else "in the project's folder"))]


def _setup_cfg(folder: Path) -> tuple[dict[str, str] | None, list[str] | None]:
    """`setup.cfg`'s `[options] package_dir` (as a mapping) and `[options.packages.find] where`."""
    path = folder / "setup.cfg"
    if not _is_file(path):
        return None, None
    parser = _parsed(path)
    package_dir: dict[str, str] | None = None
    if parser.has_option("options", "package_dir"):
        package_dir = {}
        for line in parser.get("options", "package_dir").splitlines():
            if "=" in line:
                key, _, value = line.partition("=")
                package_dir[key.strip()] = value.strip()
    where = parser.get("options.packages.find", "where").split() if parser.has_option("options.packages.find", "where") else None
    return package_dir, where


def _setuptools(project: Path, folder: Path, setuptools: Mapping[str, Any], where: str) -> list[Root]:
    package_dir = setuptools.get("package-dir")
    find = setuptools.get("packages", {})
    finds = list(find["find"].get("where", ["."])) if isinstance(find, Mapping) and isinstance(find.get("find"), Mapping) else None
    stated = "`pyproject.toml`'s `[tool.setuptools]`"
    if package_dir is None and finds is None:
        cfg_dir, cfg_where = _setup_cfg(folder)
        package_dir, finds, stated = cfg_dir, cfg_where, "`setup.cfg`'s `[options]`"
    if isinstance(package_dir, Mapping) and package_dir:
        if any(key != "" for key in package_dir):
            # A package mapped to a folder of another name is installed by setuptools' editable finder, which
            # puts no folder on the path: none is derived, and the environment names the finder (ADR-026 clause 3).
            return []
        return [_root(project, folder / str(package_dir[""]), f"{where}'s build backend, setuptools, maps the packages to `package-dir` {package_dir['']!r} ({stated})")]
    if finds is not None:
        inside = [w for w in finds if os.path.normpath(w) != "."]
        if inside:
            return [_root(project, folder / str(w), f"{where}'s build backend, setuptools, finds packages `where` {w!r} ({stated})") for w in inside]
    elif _is_file(folder / "setup.py"):
        raise RootsNotRead(
            f"{where}: a `setup.py` may state the layout in code, which eess-py does not run; state it in "
            "`[tool.setuptools]` or `setup.cfg`, or name the folder in `script_dirs`"
        )
    if finds is None and _is_dir(folder / "src"):
        return [_root(project, folder / "src", f"{where}'s build backend, setuptools, finds a src layout")]
    return [_root(project, folder, f"{where}'s build backend, setuptools, installs a flat layout by an editable finder, "
                  "which puts no folder on the path: the project folder stands in for the finder")]


def _module_name(project_name: str) -> str:
    return re.sub(r"[-_.]+", "_", project_name).lower()


# ---- what pytest puts on the path ----------------------------------------------------------------------------------


@dataclass(frozen=True)
class _Config:
    values: Mapping[str, Any]
    folder: Path
    file: Path | None = None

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


def _config_in(path: Path) -> dict[str, Any] | None:
    """pytest's configuration in one of its files, or `None` where the file holds none."""
    name = path.name
    if name in ("pytest.toml", ".pytest.toml"):
        table = _toml(path)
        found = table.get("pytest", table.get("tool", {}).get("pytest"))
        return dict(found) if isinstance(found, Mapping) else {}
    if name in ("pytest.ini", ".pytest.ini"):
        return _ini(path, "pytest") or {}
    if name == "pyproject.toml":
        tool = _toml(path).get("tool", {}).get("pytest")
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
    holds one; else the first folder with a `pyproject.toml`, or the run's, as its rootdir (pytest's
    `locate_config`). One found above the project folder is refused by name: its roots would lie outside
    the project, and dropping it would derive what pytest does not do."""
    first_pyproject: Path | None = None
    for base in (run, *run.parents):
        for name in PYTEST_CONFIGS:
            path = base / name
            if _is_file(path):
                if name == "pyproject.toml" and first_pyproject is None:
                    first_pyproject = base
                found = _config_in(path)
                if found is not None:
                    if not base.is_relative_to(project):
                        raise RootsNotRead(
                            f"pytest, run from `{_rel(project, run)}`, reads its configuration from {path}, above the project "
                            "folder: name the project from that folder, or give the run a configuration of its own"
                        )
                    return _Config(found, base, path)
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


def _starts(run: Path, config: _Config) -> list[Path]:
    """Where pytest starts collecting, run with no arguments from `run` (`_decide_args`): `testpaths`,
    each globbed from the rootdir, only where the run's folder is the rootdir, and the run's folder
    where they match nothing."""
    found: list[Path] = []
    if run == config.folder:
        for pattern in config.paths("testpaths"):
            _globbed(config.folder, pattern, follows_links=True)
            found += [Path(p) for p in sorted(glob.iglob(str(config.folder / pattern), recursive=True))]
    return found or [run]


def _skipped(folder: Path, patterns: Sequence[str]) -> bool:
    return (
        folder.name == "__pycache__"
        or any(fnmatch.fnmatch(folder.name, p) for p in patterns)
        or _is_file(folder / "pyvenv.cfg")
        or _is_file(folder / "conda-meta" / "history")
    )


def _collected(run: Path, starts: Sequence[Path], config: _Config) -> Iterator[Path]:
    """The test files and `conftest.py` files pytest collects from `starts`, in its order (folders by
    name), less what `addopts` tells it to `--ignore` (from the run's folder) or `--ignore-glob`."""
    norecurse = config.lines("norecursedirs", NORECURSE)
    files = config.lines("python_files", PYTHON_FILES)
    ignored = {Path(os.path.normpath(run / p)) for p in _option(config, "--ignore")}
    globs = [str(run / g) for g in _option(config, "--ignore-glob")]

    def left_out(entry: Path) -> bool:
        return entry in ignored or any(fnmatch.fnmatch(str(entry), g) for g in globs)

    def walk(folder: Path) -> Iterator[Path]:
        try:
            listed = [e for e in _iterdir(folder) if not left_out(e)]
        except OSError as error:
            raise RootsNotRead(f"{folder} does not read: {error}") from None
        entries = sorted(((entry, *_entry(entry)) for entry in listed), key=lambda told: (told[2], told[0].name))
        for entry, is_file, _, _ in entries:
            if is_file and (entry.name == "conftest.py" or any(fnmatch.fnmatch(entry.name, p) for p in files)):
                yield entry
        for entry, _, is_dir, is_link in entries:
            if is_dir and not is_link and not _skipped(entry, norecurse):
                yield from walk(entry)

    for start in starts:
        if _is_file(start):
            yield start
        elif _is_dir(start):
            yield from walk(start)


def _basedir(file: Path) -> Path:
    """The folder pytest's prepend mode puts first on the path to import `file`: the one above its
    topmost package, or its own where it is in none (`resolve_package_path`)."""
    package: Path | None = None
    for parent in file.parents:
        if not _is_file(parent / "__init__.py") or not parent.name.isidentifier():
            break
        package = parent
    return package.parent if package is not None else file.parent


def _as_module(file: Path) -> str:
    """The module name prepend mode imports a test file as."""
    base = _basedir(file)
    return ".".join([*file.parent.relative_to(base).parts, file.stem])


def _gathered(project: Path, folder: str, members: Sequence[str]) -> tuple[_Config, list[Path]]:
    run = project / folder
    config = _locate(run, project)
    skip = [project / m for m in members]
    starts = _starts(run, config)
    # The `conftest.py` of each folder from the rootdir down to where collecting starts, which pytest
    # loads before it collects (its `confcutdir` is the rootdir).
    above = [
        parent / "conftest.py"
        for start in starts
        for parent in reversed(start.parents)
        if parent.is_relative_to(config.folder) and _is_file(parent / "conftest.py")
    ]
    collected = [f for f in [*above, *_collected(run, starts, config)] if not any(f.is_relative_to(m) for m in skip)]
    return config, collected


def _duplicate(project: Path, collected: Iterable[tuple[str, Path]]) -> tuple[Path, Path, str] | None:
    """Two test files, of two owners, that prepend mode would import as one module: pytest stops on the
    second ("import file mismatch"), so no one run collects both."""
    seen: dict[str, tuple[str, Path]] = {}
    for owner, file in collected:
        if file.name == "conftest.py":
            continue
        name = _as_module(file)
        first, other = seen.setdefault(name, (owner, file))
        if first != owner:
            return other, file, name
    return None


def _owner(project: Path, file: Path, members: Sequence[str]) -> str:
    return next((m for m in sorted(members, key=len, reverse=True) if file.is_relative_to(project / m)), ".")


def _evidence(project: Path, members: Sequence[str]) -> tuple[str | None, str | None]:
    """What the files suggest of how a workspace's tests run, as advice and never acted on: test files of
    two members that would import as one module (one run cannot collect them, so `"members"`), and the
    root configuration's `testpaths` that reach into members (`"together"`)."""
    everything: list[tuple[str, Path]] = []
    for member in members:
        member_config, collected = _gathered(project, member, [])
        if _mode(member_config) in ("prepend", "append"):
            everything += [(member, f) for f in collected]
    clash = _duplicate(project, everything)
    apart = (
        f"`{_rel(project, clash[0])}` and `{_rel(project, clash[1])}` both import as `{clash[2]}`, so pytest cannot run them "
        "together (\"import file mismatch\"): `runs=\"members\"`"
    ) if clash is not None else None
    reached = _reached(project, members)
    together = (
        f"the root's `testpaths` reach into members ({', '.join(reached)}): `runs=\"together\"`" if reached else None
    )
    return apart, together


def _reached(project: Path, members: Sequence[str]) -> list[str]:
    """The folders of members that the project folder's own configuration's `testpaths` collect."""
    config = _locate(project, project)
    if config.folder != project or not config.paths("testpaths"):
        return []
    return [_rel(project, p) for p in _starts(project, config) if p != project and any(p.is_relative_to(project / m) for m in members)]


def _decide(project: Path, members: Sequence[str], given: str | None) -> tuple[str, str, str | None]:
    """How the workspace's tests run, which the caller says (ADR-026 clause 2: what no file can show is
    the caller's, as a script folder is): its files may suggest it, and a refusal says what they
    suggest, but nothing is inferred. Refused, too, where the files prove pytest cannot run as said. The
    mode, why, and what of the configuration says otherwise than the caller, where something does."""
    if given not in ("members", "together"):
        apart, together = _evidence(project, members)
        advice = "; ".join(a for a in (apart, together) if a) or "they suggest neither"
        said = f"`runs` is {given!r}, which is neither" if given is not None else "the workspace's runs are not given"
        raise RootsNotRead(
            f"{said}: pass `runs=\"members\"` where each member's tests run on their own (one member's `conftest.py` and "
            "test folders are then never another's), or `runs=\"together\"` where one run of pytest from the project folder "
            f"collects them all (every member's test folders on the path at once). What the files suggest: {advice}"
        )
    if given == "together":
        config, collected = _gathered(project, ".", [])
        if _mode(config) in ("prepend", "append"):
            clash = _duplicate(project, ((_owner(project, f, members), f) for f in collected))
            if clash is not None:
                one, two, name = clash
                raise RootsNotRead(
                    f"`runs=\"together\"`, and pytest cannot run them together: `{_rel(project, one)}` and `{_rel(project, two)}` "
                    f"both import as `{name}` (\"import file mismatch\"); pass `runs=\"members\"`"
                )
        return "together", "the caller said the workspace's tests run together (`runs=\"together\"`)", None
    reached = _reached(project, members)
    contradicts = f"the root's `testpaths` would collect {', '.join(reached)} together, which the caller says is not how they run" if reached else None
    note = f"; {contradicts}" if contradicts else ""
    return "members", f"the caller said each member's tests run on their own (`runs=\"members\"`){note}", contradicts


def _run(project: Path, folder: str, members: Sequence[str], why: str, keep: bool = False) -> Run | None:
    """The run of pytest from `folder`; `members`: the folders of the members run on their own, which a
    run from the project's folder does not collect. `None` where it collects nothing, for nothing is
    then run there, unless `keep`."""
    config, collected = _gathered(project, folder, members)
    where = _rel(project, config.file) if config.file is not None else None
    roots = [
        _root(project, config.folder / p, f"pytest's `pythonpath` in `{where}`",
              f"take it out of `pythonpath` in `{where}`, where no test imports from it")
        for p in config.paths("pythonpath")
    ]
    mode = _mode(config)
    if mode in ("prepend", "append"):
        # Each folder the rule puts on the path, with every file that puts it there: all of them are what makes it a root.
        by: dict[Path, list[Path]] = {}
        for file in collected:
            by.setdefault(_basedir(file), []).append(file)
        for base, files in by.items():
            reason = f"pytest's {mode} rule, run from `{folder}`, for `{_rel(project, files[0])}`: the first folder up from it without `__init__.py`"
            roots.append(_root(project, base, reason, _uncollected(project, project / folder, config, files)))
    if not collected and not keep:
        return None
    return Run(folder, why, mode, tuple(_unique(roots)))


def _uncollected(project: Path, run: Path, config: _Config, files: Sequence[Path]) -> str | None:
    """What makes a folder that pytest's prepend rule puts on the path no root, where there is something that would not
    stop pytest from collecting what it is meant to: that pytest no longer collects the `files` that put it there,
    where they are no tests. None where a `conftest.py` is among them (it says the folder is pytest's, and one above
    where collecting starts is loaded whatever `testpaths` says), and none where `testpaths` is read and set: every file
    is then one the project says pytest collects, and to rename it would silence a test (the review of #504).
    `testpaths` is read only where the run's folder is the rootdir (`_starts`), so it is offered only where it would
    be read: in the configuration the run has, or, where it has none, in one made in its folder."""
    reads_testpaths = config.file is None or config.folder == run
    if any(file.name == "conftest.py" for file in files) or (reads_testpaths and config.paths("testpaths")):
        return None
    first = f"`{_rel(project, files[0])}`"
    if len(files) == 1:
        no_tests, renamed = f"where {first} is no test", "give it a name pytest does not collect"
    else:
        no_tests = f"where the {len(files)} files pytest would collect for it ({first} and {len(files) - 1} more) are no tests"
        renamed = "give them names pytest does not collect"
    if config.file is None:
        where = f"`[tool.pytest.ini_options]` in `{_rel(project, run / 'pyproject.toml')}`"
    elif reads_testpaths:
        where = f"`{_rel(project, config.file)}`"
    else:
        return f"{no_tests}, {renamed}"
    return f"{no_tests}, name the folders pytest does collect from in `testpaths` ({where}), or {renamed}"


# ---- paths ---------------------------------------------------------------------------------------------------------


def _rel(project: Path, path: Path) -> str:
    rel = os.path.relpath(path, project)
    return PurePosixPath(*Path(rel).parts).as_posix() if rel != "." else "."


def _root(project: Path, path: Path, reason: str, remedy: str | None = None) -> Root:
    return Root(_rel(project, Path(os.path.normpath(path))), reason, remedy)


def _unique(roots: Iterable[Root]) -> list[Root]:
    """Each folder once, in the order met. One that is a root for two reasons says both, and what undoes each, for
    undoing one leaves it a root by the other; where one of them has nothing that undoes it, nothing makes it no root."""
    out: dict[str, Root] = {}
    for root in roots:
        first = out.get(root.path)
        if first is None:
            out[root.path] = root
        elif root.reason not in first.reason:
            both = None if first.remedy is None or root.remedy is None else f"{first.remedy}, and also {root.remedy}"
            out[root.path] = Root(root.path, f"{first.reason}, and {root.reason}", both)
    return list(out.values())


def _unique_str(values: Iterable[str]) -> list[str]:
    return list(dict.fromkeys(values))
