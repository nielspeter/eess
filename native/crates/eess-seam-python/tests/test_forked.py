"""`eess_binding` in a forked process (plan 0686, task 82; bugs 0887 and 0888). A fork copies the memory
of a process and one of its threads: a child judges where nothing it needs was left behind, and is
told so by name where something was, never left to wait. Run with the wheel installed:

    python native/crates/eess-seam-python/tests/test_forked.py

Each case is a process of its own, for the library's threads are the process's: once a case has
started them, no other could fork without. Each child has `BOUND` seconds and is then killed: one that
hangs fails here instead of holding the run."""

import asyncio
import json
import multiprocessing
import os
import pathlib
import pickle
import select
import signal
import subprocess
import sys
import tempfile
import threading
import unittest
import warnings
from collections.abc import Callable
from typing import Any

import eess_binding

BOUND = 20
ENVELOPE = {"version": "eess-plan/1", "cwd": "/"}


def corpus(documents: int) -> str:
    """eess-md's corpus `c`, of so many documents, each with a link to the next."""
    files = [f"d{i}.md" for i in range(documents)]
    texts = {file: f"# D\n\n[next](d{i + 1}.md)\n" for i, file in enumerate(files)}
    held = {"id": "c", "root": "/t", "documents": [[file, False, texts[file]] for file in files]}
    also = {"fileIndex": files, "roots": files, "ignore": [], "texts": texts}
    return json.dumps({**ENVELOPE, "dialect": "eess-md", "op": "corpus", **held, **also})


def rule(*steps: tuple[str, list[Any]]) -> str:
    chain = [{"name": name, "args": args} for name, args in (*steps, ("rule", [{"id": "c/links"}]))]
    return json.dumps({**ENVELOPE, "dialect": "eess-md", "op": "judge", "kind": "rule", "plan": {"chain": chain}})


#: Each document's links resolve: all but the last one's.
LINKS = rule(("links", [{"corpus": "c"}]), ("should", []), ("resolve", []))
#: The same of the links the caller's function selects.
SELECTED = rule(
    ("links", [{"corpus": "c"}]),
    ("that", []),
    ("satisfy", [{"host": 1, "description": "are looked at"}]),
    ("should", []),
    ("resolve", []),
)
KERNEL = json.dumps({**ENVELOPE, "dialect": "eess", "op": "call", "function": "generateCodeFrame", "args": ["a\nb\n", 1]})


def judged(engine: eess_binding.Engine, request: str = LINKS, host: Callable[[str], str] | None = None) -> Any:
    """What the rule was judged, without how long it took."""
    answer = json.loads(engine.judge(request) if host is None else engine.judge_with(request, host))
    if "stdout" not in answer:
        return answer
    said = json.loads(answer["stdout"])
    said.pop("ms", None)
    return said


def all_of_them(text: str) -> str:
    return json.dumps({"values": [True for _ in json.loads(text)["elements"]]})


def forked(work: Callable[[], Any], bound: float = BOUND) -> Any:
    """What `work` answers in a forked child, which ends there."""
    read, write = os.pipe()
    child = os.fork()
    if child == 0:
        os.write(write, json.dumps(work()).encode())
        os._exit(0)
    os.close(write)
    said = b""
    while True:
        if not select.select([read], [], [], bound)[0]:
            os.kill(child, signal.SIGKILL)
            os.waitpid(child, 0)
            raise AssertionError(f"the child did not answer within {bound} s")
        part = os.read(read, 1 << 16)
        if not part:
            break
        said += part
    os.close(read)
    os.waitpid(child, 0)
    return json.loads(said)


def ended(child: int) -> int:
    """The exit code of a child, which is killed where it does not end."""
    killed = threading.Timer(BOUND, os.kill, (child, signal.SIGKILL))
    killed.start()
    _, status = os.waitpid(child, 0)
    killed.cancel()
    return os.waitstatus_to_exitcode(status)


def threads() -> int:
    """How many threads of the library's this process has, as the system says."""
    names = [path.read_text().strip() for path in pathlib.Path("/proc/self/task").glob("*/comm")]
    return sum(name.startswith("eess-") for name in names)


def told(answer: Any) -> str:
    assert answer["declined"] == eess_binding.FORKED == "forked-process", answer
    assert 'multiprocessing.set_start_method("spawn")' in answer["detail"], answer
    return str(answer["detail"])


def case_a_child_judges_where_no_thread_was_left_behind() -> None:
    engine = eess_binding.Engine()

    def in_child() -> Any:
        new = eess_binding.Engine()
        new.judge(corpus(3))
        return [judged(new), json.loads(eess_binding.judge(KERNEL))]

    first = forked(in_child)
    engine.judge(corpus(3))
    here = [judged(engine), json.loads(engine.judge(KERNEL))]
    assert here[0]["judged"] is True and here[0]["examined"] == 3, here
    assert first == here, first
    assert sys.platform != "linux" or threads() == 0
    # Of the engine that judged here, with the corpus it holds.
    assert forked(lambda: [judged(engine), json.loads(engine.judge(KERNEL))]) == here


def case_a_child_is_told_where_the_librarys_threads_were_left_behind() -> None:
    engine = eess_binding.Engine()
    engine.judge(corpus(64))
    here = judged(engine)
    assert here["examined"] == 64, here
    assert sys.platform != "linux" or threads() > 0

    def in_child() -> list[Any]:
        new = eess_binding.Engine()
        said = [
            eess_binding.judge(KERNEL),
            asyncio.run(eess_binding.judge_async(KERNEL)),
            *(
                answer
                for each in (engine, new, eess_binding.Engine(threads=1))
                for answer in (
                    each.judge(LINKS),
                    each.judge_with(SELECTED, all_of_them),
                    each.judge_texts(KERNEL, [""]),
                    each.judge_texts_with(SELECTED, [""], all_of_them),
                    asyncio.run(each.judge_async(LINKS)),
                )
            ),
        ]
        engine.clear()
        new.clear()
        # And a child of the child's.
        return [*map(json.loads, said), forked(lambda: json.loads(engine.judge(LINKS)), BOUND / 2)]

    answers = forked(in_child)
    assert len(answers) == 18, len(answers)
    for answer in answers:
        assert "had started its threads" in told(answer), answer
    assert judged(engine) == here, "the parent judges on"


def case_a_child_is_told_where_another_thread_was_judging() -> None:
    engine = eess_binding.Engine()
    engine.judge(corpus(3))
    inside, on = threading.Event(), threading.Event()
    found: list[Any] = []

    def host(text: str) -> str:
        inside.set()
        assert on.wait(BOUND)
        return all_of_them(text)

    judging = threading.Thread(target=lambda: found.append(judged(engine, SELECTED, host)), daemon=True)
    judging.start()
    assert inside.wait(BOUND)
    answer = forked(lambda: json.loads(engine.judge(LINKS)))
    assert "while eess was judging there" in told(answer), answer
    on.set()
    judging.join(BOUND)
    assert found[0]["examined"] == 3, found
    # Nothing is in the library now, so the next child judges.
    assert forked(lambda: judged(engine))["examined"] == 3


def case_a_call_that_raised_is_no_longer_in_the_library() -> None:
    engine = eess_binding.Engine()
    engine.judge(corpus(3))

    def broken(_: str) -> str:
        raise KeyError("mine")

    try:
        engine.judge_with(SELECTED, broken)
    except KeyError:
        pass
    else:
        raise AssertionError("nothing was raised")
    try:
        eess_binding.Engine(threads=-1)
    except ValueError:
        pass
    assert forked(lambda: judged(engine))["examined"] == 3


def left_by(leave: Callable[[str], str], documents: int) -> None:
    """A rule whose function forks, the child leaving it by `leave`."""
    engine = eess_binding.Engine()
    engine.judge(corpus(documents))
    children: list[tuple[int, bytes]] = []

    def host(text: str) -> str:
        if not children:
            read, write = os.pipe()
            child = os.fork()
            if child == 0:
                os.dup2(write, 2)
                return leave(text)
            os.close(write)
            children.append((ended(child), os.read(read, 1 << 16)))
        return all_of_them(text)

    said = judged(engine, SELECTED, host)
    (code, words), = children
    assert code == 70, code
    assert words.startswith(b"eess: a rule's function forked") and b"os._exit()" in words, words
    assert words.count(b"\n") == 1, words
    assert said["examined"] == documents, said


def case_a_function_is_not_left_in_a_child_on_the_calling_thread() -> None:
    each_way(3)


def case_a_function_is_not_left_in_a_child_on_a_thread_of_its_own() -> None:
    each_way(64)


def each_way(documents: int) -> None:
    def raises(_: str) -> str:
        raise ValueError("mine")

    for leave in (all_of_them, lambda _: sys.exit(0), raises):
        left_by(leave, documents)


def case_a_child_that_ends_inside_the_function_ends_as_it_says() -> None:
    engine = eess_binding.Engine()
    engine.judge(corpus(64))
    codes: list[int | None] = []

    def host(text: str) -> str:
        child = os.fork()
        if child == 0:
            os._exit(3)
        codes.append(ended(child))
        worker = multiprocessing.get_context("fork").Process(target=sys.exit, args=(4,))
        worker.start()
        worker.join(BOUND)
        codes.append(worker.exitcode)
        return all_of_them(text)

    assert judged(engine, SELECTED, host)["examined"] == 64
    assert codes == [3, 4], codes


CASES = {name: case for name, case in globals().items() if name.startswith("case_")}


@unittest.skipUnless(hasattr(os, "fork"), "this system has no fork")
class Forked(unittest.TestCase):
    def test_each_case_in_a_process_of_its_own(self) -> None:
        for name in CASES:
            with self.subTest(name), tempfile.TemporaryDirectory() as folder:
                ran = subprocess.run(
                    [sys.executable, os.path.abspath(__file__), name], cwd=folder, capture_output=True, text=True, timeout=8 * BOUND
                )
                self.assertEqual((ran.returncode, ran.stdout), (0, f"{name}\n"), ran.stderr)

    def test_a_refusal_of_the_loaders_is_the_same_after_pickling(self) -> None:
        made = eess_binding.Declined("a-reason", "its words")
        made.add_note("a note")
        again = pickle.loads(pickle.dumps(made))
        self.assertEqual((type(again), str(again), vars(again)), (type(made), str(made), vars(made)))
        self.assertEqual((again.reason, again.detail), ("a-reason", "its words"))


if __name__ == "__main__":
    if len(sys.argv) == 2 and sys.argv[1] in CASES:
        # From 3.12 Python warns of a fork beside other threads, which is what these cases are about.
        warnings.simplefilter("ignore", DeprecationWarning)
        CASES[sys.argv[1]]()
        print(sys.argv[1])
    else:
        unittest.main()
