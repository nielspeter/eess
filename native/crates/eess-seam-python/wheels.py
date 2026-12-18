"""Builds eess-binding's wheels (plan 0686, tasks 46 and 47): the platform's abi3 wheel with maturin,
and the `py3-none-any` one with the loader alone. Both take `packages/binding/package.json`'s
version, as the Node library does: their `pyproject.toml`s must say it (`npm run version-packages`
writes them; `check:release` holds them equal), and the library is built with
`EESS_BINDING_VERSION` set to it, so its `version()` says it too. A wheel of this platform is then
loaded from its file and refused, as `build:native` refuses a library, where it reports another
version, does not unwind or does not load: wherever the wheel was built for the machine building it,
`--target` given or not, as `build:native` checks wherever the platform is the host's. No wheel may
carry Python's bytecode cache.

The licence and the third-party notices are `packages/binding`'s, the files the npm package ships:
copied beside each `pyproject.toml` for the build (git ignores the copies) and taken out after, and a
wheel whose `.dist-info/licenses/` does not hold them, as they are, is refused. A build by maturin
alone, without them there, makes a wheel without them, which this refuses.

    python wheels.py [--profile binding|binding-quick] [--target <rust target>]
                     [--compatibility <tag>] [--out <folder>] [--only platform|fallback]

(`--out` is `native/target/wheels` by default.)
`MATURIN` names the maturin command (`maturin` by default; CI's `pipx run maturin==1.16.0`); the
fallback is built with `uv build`, or `python -m pip wheel` where there is no uv. Standard library
only."""

from __future__ import annotations

import argparse
import json
import os
import pathlib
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
from typing import NoReturn

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parents[2]
MANIFESTS = (HERE / "pyproject.toml", HERE / "fallback" / "pyproject.toml")
BINDING = REPO / "packages/binding"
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


def platform_wheel(version: str, args: argparse.Namespace, out: pathlib.Path) -> pathlib.Path:
    before = set(out.glob("*.whl"))
    command = [*shlex.split(os.environ.get("MATURIN", "maturin")), "build", "--locked", "--profile", args.profile]
    command += ["--out", str(out)]
    if args.target:
        command += ["--target", args.target]
    if args.compatibility:
        command += ["--compatibility", args.compatibility]
    env = {**os.environ, "EESS_BINDING_VERSION": version}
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
    host = host_target()
    if loaded_here(args.target, host):
        loads(wheel, version)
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


def fallback_wheel(version: str, out: pathlib.Path) -> pathlib.Path:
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
    return wheel


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--profile", default="binding", choices=["binding", "binding-quick"])
    parser.add_argument("--target")
    parser.add_argument("--compatibility")
    parser.add_argument("--out", type=pathlib.Path, default=REPO / "native/target/wheels")
    parser.add_argument("--only", choices=["platform", "fallback"])
    args = parser.parse_args()
    version = the_version()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    for kind in ("platform", "fallback"):
        if args.only not in (None, kind):
            continue
        started = time.monotonic()
        wheel = platform_wheel(version, args, out) if kind == "platform" else fallback_wheel(version, out)
        print(f"wheels: {wheel} ({kind}, {version}, {wheel.stat().st_size:,} bytes) in {time.monotonic() - started:.1f} s")


if __name__ == "__main__":
    main()
