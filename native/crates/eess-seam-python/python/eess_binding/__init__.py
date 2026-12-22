"""How eess loads its native engines from Python (finding 4150), as `@nielspeter/eess-binding`'s
`load.cjs` does from Node. The library is the extension `eess_binding._native`, in the wheel of each
platform the release ships (plan 0686, task 46); this module is what a caller imports.

Never raises on import: where no library is installed (the `py3-none-any` wheel, which pip and uv
choose on a platform the release ships none for: task 47), or the library does not load, does not
read eess's plan format or would abort on a panic, every request is answered
`{"declined": "no-binary-for-this-platform", "detail": …}` (ADR-025 clause 5's list), the detail
naming the platform found and the platforms the release ships, and `Predicates` raises `Declined`
with the same words. Nothing answers in the library's place.

Requests and answers are `eess-plan/1` (native/conformance/eess-plan-1.schema.json). A judged answer
is `{"stdout", "stderr", "exit"}`: `answered()` writes its stderr where the command line would have,
on this process's stderr, and gives the rest back (finding 4178). A request that names
`"framed": true` has its judged answer framed (finding 4546): `parse()` and `answered()` read both
forms. `environment()` is what of an environment a request carries: the variables the library's
engines read (finding 4545). Every judging call releases the interpreter; `judge_async` runs one on a
worker thread, for asyncio (finding 4162).

`Engine.judge_with(request, host)` judges a rule that has functions of its caller's (plan 0686, task
84): the engine calls `host` with one JSON text and is answered with one, on the thread that asked."""

from __future__ import annotations

import asyncio
import importlib.metadata
import importlib.util
import json
import os
import platform as _platform
import sys
import sysconfig
from collections.abc import Callable, Mapping, Sequence
from typing import Any, Final

__all__ = [
    "NO_LIBRARY",
    "PLATFORMS",
    "READS",
    "Declined",
    "Engine",
    "Predicates",
    "answered",
    "available",
    "environment",
    "here",
    "judge",
    "judge_async",
    "not_loaded",
    "unsupported",
    "parse",
    "version",
    "why",
]

#: The plan formats this loader writes; a library that reads none of them is not used.
READS: Final[list[str]] = ["eess-plan/1"]

#: The platforms the release ships a library for, as Node's loader names them: the napi targets of
#: `packages/binding/package.json`, which the binding's tests hold this equal to.
PLATFORMS: Final[tuple[str, ...]] = ("linux-x64-gnu", "linux-arm64-gnu", "darwin-arm64")

#: The refusal's name, one of ADR-025 clause 5's.
NO_LIBRARY: Final = "no-binary-for-this-platform"


def here() -> str:
    """This platform as the release names its libraries (`linux-x64-gnu`, `darwin-arm64`,
    `win32-x64-msvc`): on Linux, glibc or musl by what the C library says of itself."""
    machine = _platform.machine().lower()
    cpu = {"x86_64": "x64", "amd64": "x64", "aarch64": "arm64", "arm64": "arm64"}.get(machine, machine)
    if sys.platform.startswith("linux"):
        try:
            libc = os.confstr("CS_GNU_LIBC_VERSION") or ""
        except (ValueError, OSError):
            libc = ""
        return f"linux-{cpu}-{'gnu' if libc.startswith('glibc') else 'musl'}"
    if sys.platform == "win32":
        return f"win32-{cpu}-msvc"
    return f"{sys.platform}-{cpu}"


def unsupported() -> str | None:
    """This interpreter, where the release ships no library for it on any platform: its libraries are
    abi3 wheels, which install only on CPython with the GIL (pip and uv choose the `py3-none-any`
    wheel for a free-threaded CPython or another implementation). `None` where it ships them."""
    version = ".".join(str(part) for part in sys.version_info[:3])
    name = sys.implementation.name
    if name != "cpython":
        named = {"pypy": "PyPy", "graalpy": "GraalPy"}.get(name, name)
        return f"{named} {version}"
    if sysconfig.get_config_var("Py_GIL_DISABLED"):
        return f"free-threaded CPython {version}"
    return None


def not_loaded(error: ImportError | None, at: str, interpreter: str | None = None, installed: str | None = None) -> str:
    """Why no library loaded, in words a user can act on, naming the platform found and the platforms
    the release ships: the interpreter is one no library is shipped for (`interpreter`, as
    `unsupported()` names it); the platform is one none is shipped for; the wheel installed has none
    (`error` is `None`: the package holds no extension), though one is shipped for this platform, and
    how to install it (`installed`: the version installed); or the one it holds did not load (`error`,
    what importing it raised)."""
    shipped = ", ".join(PLATFORMS)
    if interpreter is not None:
        return (
            f"{at}, {interpreter}: the release ships no library for this interpreter, only for CPython 3.12 to "
            f"3.15 with the GIL, on {shipped}: run the rules with one of those"
        )
    if error is None:
        if at in PLATFORMS:
            pinned = "" if installed is None else f"=={installed}"
            return (
                f"{at}: the eess-binding installed has no library (its py3-none-any wheel), though the release "
                f"ships one for {shipped}, this platform among them: install it again, "
                f"`pip install --force-reinstall eess-binding{pinned}` (or `uv pip install --reinstall "
                f"eess-binding{pinned}`)"
            )
        return f"{at}: the release ships no library for this platform, only for {shipped}"
    first = str(error).split("\n", 1)[0]
    return f"{at}: eess-binding's library did not load ({first})"


def _installed() -> str | None:
    try:
        return importlib.metadata.version(__name__.replace("_", "-"))
    except importlib.metadata.PackageNotFoundError:
        return None


class Declined(RuntimeError):
    """A refusal by name (ADR-025 clause 5), raised by a door that answers no JSON where no library
    loaded: `reason` is the refusal's name, `detail` its words."""

    def __init__(self, reason: str, detail: str) -> None:
        super().__init__(f"{reason}: {detail}")
        self.reason = reason
        self.detail = detail


#: Why no library is used, where none is; `None` where one is.
why: str | None = None
# The environment variables the library's engines read, as its version() names them.
_env_read: list[str] | None = None
# Where the package holds no extension, importing it would raise an error that names the package's
# own half-run import, not the missing library: so it is looked for first.
try:
    if importlib.util.find_spec(f"{__name__}._native") is None:
        raise LookupError
    from . import _native
except LookupError:
    why = not_loaded(None, here(), unsupported(), _installed())
except ImportError as error:
    why = not_loaded(error, here(), unsupported(), _installed())
else:
    _said = json.loads(_native.version())
    if not all(r in _said["reads"] for r in READS):
        why = f"the library reads {', '.join(_said['reads'])}, not {', '.join(READS)}"
    elif _said.get("unwinds") is not True:
        why = "the library was built to abort on a panic, which would end this process"
    elif isinstance(_said.get("env"), list):
        _env_read = [str(name) for name in _said["env"]]

#: Whether a library is used; where not, `why` says why and every request is declined.
available: bool = why is None
_declined: Final = json.dumps({"declined": NO_LIBRARY, "detail": why}, separators=(",", ":"))


def parse(text: str) -> dict[str, Any]:
    """An answer's text, read, nothing written. A framed judged answer is its head (`stderr`, `exit`),
    and `stdout` the text after the first line break, as the command wrote it: no JSON text in one
    line has a line break in it, so one that has is framed."""
    head, framed, stdout = text.partition("\n")
    if not framed:
        whole: dict[str, Any] = json.loads(text)
        return whole
    answer: dict[str, Any] = json.loads(head)
    answer["stdout"] = stdout
    return answer


def answered(text: str) -> dict[str, Any]:
    """An answer's text, read: a judged answer's stderr is written on this process's stderr."""
    answer = parse(text)
    if answer.get("stderr"):
        sys.stderr.write(answer["stderr"])
    return answer


def environment(env: Mapping[str, str] | None = None) -> dict[str, str]:
    """What of `env` (by default this process's environment) a request carries: the variables the
    library's engines read, each that is set; all of it for a library that names none."""
    env = os.environ if env is None else env
    names = _env_read if _env_read is not None else list(env)
    return {name: env[name] for name in names if name in env}


def judge(request: str) -> str:
    """One request on a fresh engine: nothing is kept. Other Python threads run meanwhile."""
    if not available:
        return _declined
    return _native.judge(request)


def version() -> str:
    """`{"binding", "reads", "dialects", "unwinds", "planted", …}`: what the library is and which
    plan formats it reads; where none is used, a library that reads nothing."""
    if not available:
        return json.dumps(
            {"binding": None, "reads": [], "dialects": [], "unwinds": False, "planted": False}, separators=(",", ":")
        )
    return _native.version()


async def judge_async(request: str) -> str:
    """`judge`, on a worker thread: the event loop runs while it judges."""
    return await asyncio.to_thread(judge, request)


class Engine:
    """A handle that keeps loaded projects and corpora between requests, until `clear()` or
    collection. `Engine(threads=n)` judges on a pool of its own of `n` threads (1 to the machine's
    cores; any other number raises `ValueError`); left out, on the library's shared pool. Where no
    library is used, every request it is given is declined.

    Any thread may use it. A request waits for one that is being judged, but not for one that is
    inside a function of its caller's (`judge_with`), which may itself be waiting for it: a request
    made then, by the function or by any other thread, is judged on another handle, which is kept.
    So a rule judged from inside a rule's function reads the project a second time and holds it
    twice. On one thread, requests are judged at most 16 deep inside one another's functions, and one
    more is declined by name (`handle-already-judging`).

    Which handle judges a request is not the caller's to say, so what one request leaves for the next
    is not certain to be there where functions or threads are inside one another. What is loaded by
    name (eess-md's `corpus`) is held by the handle that answered: a rule that reaches another handle
    is declined where that one never held the name, and is judged on the corpus it held then where it
    did, which may be an older one. Load the corpus and judge it with no request of another thread's or
    function's between them. What the run records for its report is the handle's own too.

    `clear()` drops what every handle keeps, one that is judging as soon as it is done, and waits
    for none."""

    def __init__(self, threads: int | None = None) -> None:
        self._inner = _native.Engine(threads) if available else None
        self._threads = threads or 0

    @property
    def threads(self) -> int:
        """How many threads the handle judges on."""
        return self._threads if self._inner is None else self._inner.threads

    def judge(self, request: str) -> str:
        return _declined if self._inner is None else self._inner.judge(request)

    def judge_with(self, request: str, host: Callable[[str], str]) -> str:
        """`judge`, for a rule with functions of its caller's: `host` is called with each call the
        engine makes, one JSON text, and answers one. It runs on this thread, in this context. What it
        raises is raised here, the same object, `KeyboardInterrupt` too: nothing more is asked of it,
        and there is no answer. The words an author reads for a function that failed are the
        caller's to add.

        On Python 3.12, a process that exits while a daemon thread is inside `host` may end with a
        signal after its work is done, so with an exit code that is not 0: that Python ends the thread
        by unwinding its stack, the engine's frames too. `Predicates.run` is the same. Join the
        thread, or have `host` return, before the process exits."""
        return _declined if self._inner is None else self._inner.judge_with(request, host)

    def judge_texts(self, request: str, texts: Sequence[str]) -> str:
        """`judge`, for a request that names its files' texts, `{"$text": i}` for `texts[i]`, and does
        not hold them (finding 5725)."""
        return _declined if self._inner is None else self._inner.judge_texts(request, texts)

    def judge_texts_with(self, request: str, texts: Sequence[str], host: Callable[[str], str]) -> str:
        """`judge_with`, the texts handed as `judge_texts` takes them."""
        return _declined if self._inner is None else self._inner.judge_texts_with(request, texts, host)

    async def judge_async(self, request: str) -> str:
        return await asyncio.to_thread(self.judge, request)

    def clear(self) -> None:
        if self._inner is not None:
            self._inner.clear()


class Predicates:
    """A caller's combination compiled by the kernel for one door (ADR-025 amendment 3): the
    extension's `Predicates`, documented there. Where no library is used, making one raises
    `Declined`."""

    def __init__(self, program: Sequence[int], door: int, matcher: bool = False) -> None:
        if not available:
            raise Declined(NO_LIBRARY, why or "no library is used")
        self._inner = _native.Predicates(program, door, matcher)

    def run(
        self,
        leaves: Sequence[object],
        slots: Sequence[object],
        elements: object,
        refuse: Callable[[object], object],
    ) -> Any:
        return self._inner.run(leaves, slots, elements, refuse)
