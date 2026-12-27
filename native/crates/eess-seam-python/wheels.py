"""Builds eess-binding's wheels (plan 0686, tasks 46 and 47): the platform's abi3 wheel with maturin,
and the `py3-none-any` one with the loader alone. Both take `packages/binding/package.json`'s
version, as the Node library does: their `pyproject.toml`s must say it (`npm run version-packages`
writes them; `check:release` holds them equal), and the library is built with
`EESS_BINDING_VERSION` set to it, so its `version()` says it too. A wheel of this platform is then
loaded from its file and refused, as `build:native` refuses a library, where it reports another
version, does not unwind or does not load: wherever the wheel was built for the machine building it,
`--target` given or not, as `build:native` checks wherever the platform is the host's. No wheel may
carry Python's bytecode cache. `--only py` builds the pure-Python packages' wheels beside them, all of them
(`PACKAGES`: `eess`, then each dialect), each of which must say its `package.json`'s version and take the version
this build makes of those it stands on.

`--preview` names the build: every wheel's version gains the local segment `+<time>.g<sha>`, the
commit's time in seconds and its sha (and `.dirty<seconds>` where tracked files have changed), its
library reports it, and each package asks for exactly that build of the others, so a wheel rebuilt from another
commit is another version, which an installer neither takes from its cache for the old one nor
mixes with the other's. The commit's time orders the builds and needs no history, as a shallow
checkout has none. A release is built without it: PyPI refuses a local version.

`--release <folder>` builds nothing: it reads the wheels a release is about to upload (plan 0686, task 69)
and refuses the folder unless it holds, and holds only, one `eess-binding` wheel for each platform
`packages/binding/package.json` claims, the fallback, and one wheel of each of `PACKAGES`, each named,
stamped and asking for the others as its manifest says, none with a preview's local version, and none
without the page PyPI shows of it, or with a page that says it is not on PyPI.

The licence and the third-party notices are `packages/binding`'s, the files the npm package ships:
copied beside each `pyproject.toml` for the build (git ignores the copies) and taken out after, and a
wheel whose `.dist-info/licenses/` does not hold them, as they are, is refused. A build by maturin
alone, without them there, makes a wheel without them, which this refuses.

    python wheels.py [--profile binding|binding-quick] [--target <rust target>]
                     [--compatibility <tag>] [--out <folder>] [--only platform|fallback|py]…
                     [--preview]
    python wheels.py --release <folder>

(`--out` is `native/target/wheels` by default; `--only` may be given more than once.)
`MATURIN` names the maturin command (`maturin` by default; CI's `pipx run maturin==1.16.0`); the
fallback is built with `uv build`, or `python -m pip wheel` where there is no uv. Standard library
only."""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import pathlib
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
import tomllib
import zipfile
from collections.abc import Iterator
from contextlib import contextmanager
from typing import Any, NoReturn

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parents[2]
MANIFESTS = (HERE / "pyproject.toml", HERE / "fallback" / "pyproject.toml")
BINDING = REPO / "packages/binding"
#: The pure-Python packages, each after those it stands on: the kernel, then the dialects, and last the one
#: that binds two of them.
PACKAGES = (
    REPO / "packages/core/python",
    REPO / "packages/md/python",
    REPO / "packages/gherkin/python",
    REPO / "packages/mermaid/python",
    REPO / "packages/py",
    REPO / "packages/crossvalidate/python",
)
#: The platform tag of the wheel each Rust target of `packages/binding/package.json`'s `napi.targets` is
#: released as: the floors `native-platforms.yml` builds at (glibc 2.28, macOS 11).
PLATFORM_TAGS = {
    "x86_64-unknown-linux-gnu": "manylinux_2_28_x86_64",
    "aarch64-unknown-linux-gnu": "manylinux_2_28_aarch64",
    "aarch64-apple-darwin": "macosx_11_0_arm64",
}
#: The licence files each wheel ships, from the binding package: the platform wheel carries others'
#: compiled code, so their notices; the fallback carries eess's loader alone.
LICENCES = {"platform": ("LICENSE", "THIRD-PARTY-NOTICES.md"), "fallback": ("LICENSE",)}


def die(message: str) -> NoReturn:
    print(f"wheels: {message}", file=sys.stderr)
    raise SystemExit(1)


def the_version() -> str:
    """`packages/binding/package.json`'s version, which every manifest here must say."""
    version: str = json.loads((REPO / "packages/binding/package.json").read_text(encoding="utf-8"))["version"]
    for manifest in MANIFESTS:
        said = tomllib.loads(manifest.read_text(encoding="utf-8"))["project"]["version"]
        if said != version:
            die(
                f"{manifest.relative_to(REPO)} says {said}, packages/binding/package.json {version}: "
                "run `node scripts/write-python-versions.mjs`"
            )
    return version


def platform_wheel(version: str, args: argparse.Namespace, out: pathlib.Path, label: str | None) -> pathlib.Path:
    before = set(out.glob("*.whl"))
    command = [*shlex.split(os.environ.get("MATURIN", "maturin")), "build", "--locked", "--profile", args.profile]
    command += ["--out", str(out)]
    if args.target:
        command += ["--target", args.target]
    if args.compatibility:
        command += ["--compatibility", args.compatibility]
    reported = version if label is None else f"{version}+{label}"
    env = {**os.environ, "EESS_BINDING_VERSION": reported}
    with licences_in(HERE, "platform"):
        built = subprocess.run(command, cwd=HERE, env=env).returncode
    if built != 0:
        die(f"{' '.join(command)} failed")
    made = [w for w in set(out.glob("*.whl")) - before if "-abi3-" in w.name] or [
        w for w in out.glob(f"eess_binding-{version}-cp*-abi3-*.whl")
    ]
    if len(made) != 1:
        die(f"maturin wrote {len(made)} abi3 wheels into {out}, not one")
    wheel = made[0]
    if not wheel.name.startswith(f"eess_binding-{version}-"):
        die(f"{wheel.name} is not version {version}")
    holds_only(wheel, "platform")
    if label is not None:
        wheel = restamped(wheel, label, {})
    host = host_target()
    if loaded_here(args.target, host):
        loads(wheel, reported)
    else:
        print(f"wheels: {wheel.name} is built for {args.target}, not this {host}: not loaded here")
    return wheel


def host_target() -> str:
    """The Rust target of this machine, as the pinned toolchain's `rustc -vV` names it."""
    ran = subprocess.run(["rustc", "-vV"], cwd=HERE, capture_output=True, text=True)
    host = next((line[len("host: "):] for line in ran.stdout.splitlines() if line.startswith("host: ")), None)
    if ran.returncode != 0 or host is None:
        die(f"rustc -vV names no host: {ran.stderr.strip()}")
    return host


def loaded_here(target: str | None, host: str) -> bool:
    """Whether a wheel built for `target` (this machine's where none is given) runs here."""
    return target is None or target == host


#: What each wheel's package holds, and nothing else: no bytecode cache that maturin takes from a
#: `python/` an import of the source wrote one into.
HOLDS = {
    "platform": {"eess_binding/__init__.py", "eess_binding/_native.pyi", "eess_binding/py.typed", "eess_binding/_native"},
    "fallback": {"eess_binding/__init__.py", "eess_binding/py.typed"},
}


def label_of(committed: int, sha: str, dirty_at: int | None) -> str:
    """A preview build's local version segment: the commit's time orders it, the sha names it."""
    label = f"{committed}.g{sha}"
    return label if dirty_at is None else f"{label}.dirty{dirty_at}"


def preview_label() -> str:
    """This checkout's preview label, from git."""

    def git(*command: str) -> subprocess.CompletedProcess[str]:
        # A container's user may not own the checkout, which git then refuses as dubious.
        safe = ["-c", f"safe.directory={REPO}"]
        return subprocess.run(["git", *safe, *command], cwd=REPO, capture_output=True, text=True)

    committed, sha = git("log", "-1", "--format=%ct", "HEAD"), git("rev-parse", "--short=8", "HEAD")
    if committed.returncode != 0 or sha.returncode != 0:
        die(f"--preview names the build by its commit, and git does not say it: {committed.stderr.strip() or sha.stderr.strip()}")
    clean = git("diff", "--quiet", "HEAD").returncode == 0
    return label_of(int(committed.stdout), sha.stdout.strip(), None if clean else int(time.time()))


def restamped(wheel: pathlib.Path, label: str, pins: dict[str, str]) -> pathlib.Path:
    """`wheel` again, its version `<version>+<label>` in its name, its `.dist-info` and its `METADATA`,
    what it asks for of each of `pins` (its one `Requires-Dist: <name>…`) exactly the version given there, and its
    `RECORD` written again; the old file is removed. A package the wheel does not ask for, or a wheel already
    stamped, is refused."""
    name, version, rest = wheel.name.split("-", 2)
    if "+" in version:
        die(f"{wheel.name} is stamped already")
    stamped = f"{version}+{label}"
    old, new = f"{name}-{version}.dist-info/", f"{name}-{stamped}.dist-info/"
    target = wheel.with_name(f"{name}-{stamped}-{rest}")
    with zipfile.ZipFile(wheel) as opened:
        entries = [(info, opened.read(info)) for info in opened.infolist()]
    written: list[tuple[zipfile.ZipInfo, bytes]] = []
    for info, data in entries:
        renamed = new + info.filename[len(old):] if info.filename.startswith(old) else info.filename
        if renamed == f"{new}METADATA":
            text = data.decode("utf-8")
            if f"\nVersion: {version}\n" not in text:
                die(f"{wheel.name}'s METADATA does not say version {version}")
            text = text.replace(f"\nVersion: {version}\n", f"\nVersion: {stamped}\n", 1)
            for pinned, to in pins.items():
                asked = re.compile(rf"^Requires-Dist: {re.escape(pinned)}(?![\w.-])[^;\n]*$", re.M)
                if len(asked.findall(text)) != 1:
                    die(f"{wheel.name} asks for {pinned} {len(asked.findall(text))} times, not once")
                text = asked.sub(f"Requires-Dist: {pinned}=={to}", text)
            data = text.encode("utf-8")
        copy = zipfile.ZipInfo(renamed, date_time=info.date_time)
        copy.external_attr, copy.compress_type = info.external_attr, zipfile.ZIP_DEFLATED
        written.append((copy, data))
    record = f"{new}RECORD"
    lines = []
    for info, data in written:
        if info.filename != record:
            digest = base64.urlsafe_b64encode(hashlib.sha256(data).digest()).rstrip(b"=").decode()
            lines.append(f"{info.filename},sha256={digest},{len(data)}")
    lines.append(f"{record},,")
    with zipfile.ZipFile(target, "w") as out:
        for info, data in written:
            out.writestr(info, "\n".join(lines) + "\n" if info.filename == record else data)
    wheel.unlink()
    return target


def held(name: str) -> str:
    """A wheel's file as `HOLDS` names it: the extension by its stem, whatever its suffix."""
    native = name.startswith("eess_binding/_native.") and not name.endswith(".pyi")
    return "eess_binding/_native" if native else name


@contextmanager
def licences_in(folder: pathlib.Path, kind: str) -> Iterator[None]:
    """The binding package's licence files copied into `folder` while a build reads them."""
    copied = [folder / name for name in LICENCES[kind]]
    try:
        for to in copied:
            shutil.copyfile(BINDING / to.name, to)
        yield
    finally:
        for to in copied:
            to.unlink(missing_ok=True)


def unexpected(wheel: pathlib.Path, kind: str) -> list[str]:
    """What a wheel holds outside its `.dist-info` that its kind does not, what it lacks, and each
    licence file of the binding package it does not ship as it is."""
    with zipfile.ZipFile(wheel) as opened:
        listed = opened.namelist()
        names = {held(n) for n in listed if ".dist-info/" not in n}
        licences = {n.rpartition("/")[2]: opened.read(n) for n in listed if ".dist-info/licenses/" in n}
    found = sorted(names - HOLDS[kind]) + sorted(f"no {m}" for m in HOLDS[kind] - names)
    for name in LICENCES[kind]:
        if name not in licences:
            found.append(f"no licenses/{name}")
        elif licences[name] != (BINDING / name).read_bytes():
            found.append(f"licenses/{name} is not packages/binding's")
    return found


def holds_only(wheel: pathlib.Path, kind: str) -> None:
    found = unexpected(wheel, kind)
    if found:
        die(f"{wheel.name} does not hold what a {kind} wheel holds: {found}")


def loads(wheel: pathlib.Path, version: str) -> None:
    """The wheel of this platform, loaded from its file in another interpreter: refused where its
    library does not load, reports another version or does not unwind."""
    with tempfile.TemporaryDirectory() as folder:
        with zipfile.ZipFile(wheel) as opened:
            opened.extractall(folder)
        code = f"import sys; sys.path.insert(0, {folder!r}); import eess_binding as b, json; "
        code += "print(json.dumps({'why': b.why, 'version': json.loads(b.version())}))"
        ran = subprocess.run([sys.executable, "-I", "-c", code], capture_output=True, text=True)
        if ran.returncode != 0:
            die(f"{wheel.name} does not load: {ran.stderr.strip().splitlines()[-1:]}")
        said = json.loads(ran.stdout)
        if said["why"] is not None:
            die(f"{wheel.name}'s library is not used: {said['why']}")
        if said["version"]["binding"] != version:
            die(f"{wheel.name}'s library reports version {said['version']['binding']}, not {version}")
        if said["version"]["unwinds"] is not True:
            die(f"{wheel.name}'s library aborts on a panic: build a binding profile")
        print(f"wheels: {wheel.name} loaded here: its library reports {version} and unwinds")


def fallback_wheel(version: str, out: pathlib.Path, label: str | None) -> pathlib.Path:
    folder = HERE / "fallback"
    uv = shutil.which("uv")
    if uv:
        command = [uv, "build", "--wheel", "--out-dir", str(out), str(folder)]
    else:
        command = [sys.executable, "-m", "pip", "wheel", "--no-deps", "--wheel-dir", str(out), str(folder)]
    with licences_in(folder, "fallback"):
        built = subprocess.run(command, cwd=HERE).returncode
    if built != 0:
        die(f"{' '.join(command)} failed")
    wheel = out / f"eess_binding-{version}-py3-none-any.whl"
    if not wheel.exists():
        die(f"no {wheel.name} in {out}")
    holds_only(wheel, "fallback")
    return wheel if label is None else restamped(wheel, label, {})


def py_wheels(version: str, out: pathlib.Path, label: str | None) -> list[pathlib.Path]:
    """The pure-Python packages' wheels, each of which must take the version this build gives those it stands on."""
    built = {"eess-binding": version}
    return [py_wheel(folder, built, out, label) for folder in PACKAGES]


def py_wheel(folder: pathlib.Path, built: dict[str, str], out: pathlib.Path, label: str | None) -> pathlib.Path:
    """One package's wheel; its version is added to `built`, for those that stand on it."""
    project = said_by(folder)
    named = {d: re.split("[=><]", d, maxsplit=1)[0] for d in project["dependencies"]}
    if not all(name in built and takes(d[len(name):], built[name]) for d, name in named.items()):
        die(f"{folder.relative_to(REPO)}/pyproject.toml asks for {project['dependencies']}, and this build is of {built}: "
            "run `node scripts/write-python-versions.mjs`")
    uv = shutil.which("uv")
    if uv:
        command = [uv, "build", "--wheel", "--out-dir", str(out), str(folder)]
    else:
        command = [sys.executable, "-m", "pip", "wheel", "--no-deps", "--wheel-dir", str(out), str(folder)]
    if subprocess.run(command, cwd=folder).returncode != 0:
        die(f"{' '.join(command)} failed")
    wheel = out / f"{project['name'].replace('-', '_')}-{project['version']}-py3-none-any.whl"
    if not wheel.exists():
        die(f"no {wheel.name} in {out}")
    built[project["name"]] = project["version"]
    if label is None:
        return wheel
    return restamped(wheel, label, {name: f"{built[name]}+{label}" for name in named.values()})


def said_by(folder: pathlib.Path) -> dict[str, Any]:
    """A pure-Python package's `[project]`, refused where its version is not its `package.json`'s (the npm
    package's beside or above it), which is the one a release bumps."""
    project: dict[str, Any] = tomllib.loads((folder / "pyproject.toml").read_text(encoding="utf-8"))["project"]
    manifest = (folder.parent if folder.name == "python" else folder) / "package.json"
    version = json.loads(manifest.read_text(encoding="utf-8"))["version"]
    if project["version"] != version:
        die(f"{folder.relative_to(REPO)}/pyproject.toml says {project['version']}, {manifest.relative_to(REPO)} {version}: "
            "run `node scripts/write-python-versions.mjs`")
    return project


def takes(asked: str, version: str) -> bool:
    """Whether `asked`, `==1.0.4`, `>=1.0.4,<2` or `>=1.0.4` as `scripts/lib/python-versions.mjs` writes it, takes
    `version`; any other form takes none."""
    def number(text: str) -> tuple[int, ...]:
        return tuple(int(n) for n in text.split("."))

    ranged = re.fullmatch(r">=(\d+\.\d+\.\d+)(?:,<(\d+(?:\.\d+)?))?", asked)
    if ranged is None:
        return asked == f"=={version}"
    return number(ranged[1]) <= number(version) and (ranged[2] is None or number(version) < number(ranged[2]))


def release_wheels(version: str) -> dict[str, tuple[str, frozenset[str]]]:
    """Each wheel file a release uploads, by its name: its distribution's name, and what it asks for of the
    family (`eess>=1.0.4,<2` as the parts of its range), from the manifests."""
    targets: list[str] = json.loads((BINDING / "package.json").read_text(encoding="utf-8"))["napi"]["targets"]
    unknown = [t for t in targets if t not in PLATFORM_TAGS]
    if unknown:
        die(f"packages/binding/package.json claims {unknown}, which `PLATFORM_TAGS` names no wheel for")
    wanted = {f"eess_binding-{version}-cp312-abi3-{PLATFORM_TAGS[t]}.whl": ("eess-binding", frozenset[str]()) for t in targets}
    wanted[f"eess_binding-{version}-py3-none-any.whl"] = ("eess-binding", frozenset())
    for folder in PACKAGES:
        project = said_by(folder)
        name, asks = str(project["name"]), list(project["dependencies"])
        wanted[f"{name.replace('-', '_')}-{project['version']}-py3-none-any.whl"] = (name, frozenset(asks_of(asks)))
    return wanted


def asks_of(requirements: list[str]) -> Iterator[str]:
    """Each requirement on a package of the family, one for each part of its range: `eess>=1.0.4`, `eess<2`."""
    for requirement in requirements:
        asked = re.fullmatch(r"(eess(?:-[a-z]+)?)(?![\w.-])\s*\(?([^;()]*)\)?", requirement.strip())
        if asked is not None:
            yield from (f"{asked[1]}{part.strip()}" for part in asked[2].split(","))


def release_problems(folder: pathlib.Path, version: str) -> list[str]:
    """What keeps `folder` from being the release: a wheel it lacks, a file that is none of the release's, and
    each wheel whose metadata does not say what its name and its manifest do."""
    wanted = release_wheels(version)
    # `uv build` leaves a `.gitignore` beside what it builds, which no upload takes.
    held = {f.name for f in folder.iterdir() if not f.name.startswith(".")} if folder.is_dir() else set()
    problems = [f"no {name}" for name in sorted(wanted.keys() - held)]
    problems += [f"{name} is no wheel of this release" for name in sorted(held - wanted.keys())]
    for name in sorted(wanted.keys() & held):
        distribution, asks = wanted[name]
        stamp = name.split("-")[1]
        with zipfile.ZipFile(folder / name) as opened:
            at = f"{name.split('-')[0]}-{stamp}.dist-info/METADATA"
            if at not in opened.namelist():
                problems.append(f"{name} holds no {at}")
                continue
            head, _, page = opened.read(at).decode("utf-8").partition("\n\n")
        lines = head.splitlines()
        if not page.strip():
            problems.append(f"{name} has no page: its metadata holds no description, so PyPI would show nothing of it")
        # A version's page cannot be edited once it is up: one that says it is not there would say so for good.
        if re.search(r"not\s+(?:yet\s+)?on\s+PyPI", page, re.I):
            problems.append(f"{name}'s page says it is not on PyPI, which a release would make false for good")
        said = {key: [line[len(key) + 2:] for line in lines if line.startswith(f"{key}: ")] for key in ("Name", "Version", "Requires-Dist")}
        if said["Name"] != [distribution]:
            problems.append(f"{name} is named {said['Name']} in its metadata, not {distribution}")
        if said["Version"] != [stamp]:
            problems.append(f"{name} says version {said['Version']} in its metadata, not {stamp}")
        asked = frozenset(asks_of(said["Requires-Dist"]))
        if asked != asks:
            problems.append(f"{name} asks for {sorted(asked)}, and its manifest for {sorted(asks)}")
    return problems


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--profile", default="binding", choices=["binding", "binding-quick"])
    parser.add_argument("--target")
    parser.add_argument("--compatibility")
    parser.add_argument("--out", type=pathlib.Path, default=REPO / "native/target/wheels")
    parser.add_argument("--only", choices=["platform", "fallback", "py"], action="append")
    parser.add_argument("--preview", action="store_true")
    parser.add_argument("--release", type=pathlib.Path, metavar="FOLDER")
    args = parser.parse_args()
    version = the_version()
    if args.release is not None:
        problems = release_problems(args.release, version)
        if problems:
            die(f"{args.release} is not the release:\n  " + "\n  ".join(problems))
        wanted = release_wheels(version)
        print(f"wheels: {args.release} holds the release: {len(wanted)} wheels of {len({d for d, _ in wanted.values()})} "
              "distributions, each named, stamped and asking for the others as its manifest says")
        return
    label = preview_label() if args.preview else None
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    for kind in ("platform", "fallback", "py"):
        if args.only is not None and kind not in args.only:
            continue
        started = time.monotonic()
        if kind == "platform":
            made = [platform_wheel(version, args, out, label)]
        elif kind == "fallback":
            made = [fallback_wheel(version, out, label)]
        else:
            made = py_wheels(version, out, label)
        for wheel in made:
            print(f"wheels: {wheel} ({kind}, {wheel.name.split('-')[1]}, {wheel.stat().st_size:,} bytes) in {time.monotonic() - started:.1f} s")


if __name__ == "__main__":
    main()
