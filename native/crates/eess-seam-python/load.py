"""How eess loads its native engines from Python (finding 4150), as eess-seam-node's load.cjs does
from Node. Never raises: where no wheel for this platform is installed, or the library does not read
eess's plan format or would abort on a panic, every request is answered
`{"declined": "no-binary-for-this-platform", …}` (ADR-025 clause 5's list).

Requests and answers are `eess-plan/1` (native/conformance/eess-plan-1.schema.json). A judged answer
is `{"stdout", "stderr", "exit"}`: `answered()` writes its stderr where the command line would have,
on this process's stderr, and gives the rest back (finding 4178). A request that names
`"framed": true` has its judged answer framed (finding 4546): `parse()` and `answered()` read both
forms. `environment()` is what of an environment a request carries: the variables the library's
engines read (finding 4545). Every judging call releases the interpreter; `judge_async` runs one on a
worker thread, for asyncio (finding 4162)."""
import asyncio
import json
import os
import platform
import sys

READS = ["eess-plan/1"]
why = None
# The environment variables the library's engines read, as its version() names them.
_env_read = None
try:
    import eess_binding as _native

    _version = json.loads(_native.version())
    if not all(r in _version["reads"] for r in READS):
        why = "the library does not read " + ", ".join(READS)
        _native = None
    elif _version.get("unwinds") is not True:
        why = "the library was built to abort on a panic, which would end this process"
        _native = None
    if _native is not None and isinstance(_version.get("env"), list):
        _env_read = _version["env"]
except ImportError as error:
    why = f"{sys.platform}-{platform.machine()}: {error}"
    _native = None

available = _native is not None
_declined = json.dumps({"declined": "no-binary-for-this-platform", "detail": why}, separators=(",", ":"))


def parse(text: str) -> dict:
    """An answer's text, read, nothing written. A framed judged answer is its head (`stderr`, `exit`),
    and `stdout` the text after the first line break, as the command wrote it: no JSON text in one
    line has a line break in it, so one that has is framed."""
    head, framed, stdout = text.partition("\n")
    if not framed:
        return json.loads(text)
    answer = json.loads(head)
    answer["stdout"] = stdout
    return answer


def answered(text: str) -> dict:
    """An answer's text, read: a judged answer's stderr is written on this process's stderr."""
    answer = parse(text)
    if answer.get("stderr"):
        sys.stderr.write(answer["stderr"])
    return answer


def environment(env=None) -> dict:
    """What of `env` (by default this process's environment) a request carries: the variables the
    library's engines read, each that is set; all of it for a library that names none."""
    env = os.environ if env is None else env
    names = _env_read if _env_read is not None else list(env)
    return {name: env[name] for name in names if name in env}


if _native:
    judge = _native.judge
    version = _native.version

    class Engine(_native.Engine):
        """A handle that keeps loaded projects and corpora between requests."""

        async def judge_async(self, request: str) -> str:
            return await asyncio.to_thread(self.judge, request)

else:

    def judge(request: str) -> str:
        return _declined

    def version() -> str:
        return json.dumps(
            {"binding": None, "reads": [], "dialects": [], "unwinds": False, "planted": False}, separators=(",", ":")
        )

    class Engine:
        def __init__(self, threads: int | None = None) -> None:
            self.threads = threads or 0

        def judge(self, request: str) -> str:
            return _declined

        async def judge_async(self, request: str) -> str:
            return _declined

        def clear(self) -> None:
            pass


async def judge_async(request: str) -> str:
    """`judge`, on a worker thread: the event loop runs while it judges."""
    return await asyncio.to_thread(judge, request)
