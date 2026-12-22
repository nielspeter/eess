"""`eess_binding.Engine`'s calls back to the caller's functions (plan 0686, task 84), for any dialect:
the calls Node's host was recorded with, what a function raises, and requests made while one runs. Run
with the wheel installed:

    python native/crates/eess-seam-python/tests/test_host_calls.py

Each test ends within `BOUND` seconds or the process does, with every thread's traceback: a request
that waits for itself never ends, and fails here instead of holding the run.
"""

import contextvars
import faulthandler
import gc
import json
import os
import pathlib
import re
import signal
import threading
import time
import unittest
import weakref
from collections.abc import Callable
from typing import Any

import eess_binding

REPO = pathlib.Path(__file__).resolve().parents[4]
RECORDED: dict[str, Any] = json.loads(
    (REPO / "native/crates/eess-seam/tests/seam/host-callback.json").read_text(encoding="utf-8")
)
CORPUS = json.dumps(RECORDED["corpus"])
#: eess-md's rule whose predicate is the caller's function 1: the notes.
NOTES = json.dumps(RECORDED["cases"][0]["request"])
BOUND = 60


def blank(answer: str) -> str:
    """An answer with its timings blanked, as `eess-seam`'s tests blank them (`support::blank`)."""
    return re.sub(r'\\"ms\\":(\{[^}]*\}|[\d.eE+-]+)', r'\\"ms\\":0', answer)


def recorded_host(text: str) -> str:
    """The host the recorded cases were made with, in Python."""
    call = json.loads(text)
    elements = call.get("elements", [])
    match call["fn"]:
        case 1:
            return json.dumps({"values": [e.startswith("notes/") for e in elements]})
        case 2:
            rule = call["context"]["rule"]
            found = [
                {"rule": rule, "element": e, "file": e, "line": 1, "message": f"{e} names b"} for e in elements if "b" in e
            ]
            return json.dumps({"violations": found})
        case 3:
            return json.dumps({"threw": "fn 3 always throws"})
        case _:
            return "nonsense"


def said(answer: str) -> Any:
    """What a request was answered, read."""
    return json.loads(json.loads(answer)["stdout"])


def noted(engine: eess_binding.Engine, meanwhile: Callable[[], object] = lambda: None) -> Any:
    """The notes rule judged on `engine`, `meanwhile` run inside its function."""

    def host(text: str) -> str:
        meanwhile()
        return recorded_host(text)

    return said(engine.judge_with(NOTES, host))


def loaded(engine: eess_binding.Engine, requests: int) -> None:
    """The corpus loaded for `requests` made at once: by name it is held where it was loaded, so it is
    loaded again inside each function."""
    engine.judge(CORPUS)
    if requests > 1:
        noted(engine, lambda: loaded(engine, requests - 1))


def started(work: Callable[[], object]) -> threading.Thread:
    thread = threading.Thread(target=work, daemon=True)
    thread.start()
    return thread


def without_time(judged: Any) -> Any:
    return {key: value for key, value in judged.items() if key != "ms"}


class HostCalls(unittest.TestCase):
    def setUp(self) -> None:
        faulthandler.dump_traceback_later(BOUND, exit=True)
        self.addCleanup(faulthandler.cancel_dump_traceback_later)
        self.engine = eess_binding.Engine()
        loaded(self.engine, 6)
        self.alone = without_time(noted(self.engine))
        self.assertIs(self.alone["judged"], True, self.alone)

    def judged(self, meanwhile: Callable[[], object]) -> None:
        """The rule judged as it is with nothing beside it."""
        self.assertEqual(without_time(noted(self.engine, meanwhile)), self.alone)

    # A call back and its answer.

    def test_the_recorded_calls_and_answers_are_nodes(self) -> None:
        engine = eess_binding.Engine()
        engine.judge(CORPUS)
        for case in RECORDED["cases"]:
            with self.subTest(case["name"]):
                calls: list[Any] = []

                def host(text: str, calls: list[Any] = calls) -> str:
                    calls.append(json.loads(text))
                    return recorded_host(text)

                request = json.dumps(case["request"])
                answer = engine.judge(request) if case.get("noHost") else engine.judge_with(request, host)
                self.assertEqual(calls, case["calls"])
                self.assertEqual(blank(answer), case["answer"])

    def test_a_rule_of_the_kernel_calls_its_functions(self) -> None:
        # Judged on the calling thread, where the notes rule's calls may cross from the pool.
        names = ["alpha", "beta", "apex"]

        def host(text: str) -> str:
            call = json.loads(text)
            if call["call"] == "select":
                return json.dumps({"admitted": [i for i, n in enumerate(names) if n.startswith("a")], "undecided": []})
            keys = ["rule", "element", "file", "line", "message"]
            found = [dict(zip(keys, (call["context"]["rule"], names[i], "w.ts", 3, "no"))) for i in call["elements"]]
            return json.dumps({"violations": found, "keys": [keys for _ in found]})

        plan = {
            "kind": "rule",
            "class": "WidgetRules",
            "describe": {"rule": "named /^a/ should not exist", "id": "w/none"},
            "id": "w/none",
            "hooks": [],
            "elements": 3,
            "predicates": [{"description": "named /^a/"}],
            "conditions": [{"description": "not exist", "cardinality": True}],
            "reachedShould": True,
            "misplaced": [],
        }
        request = {"version": "eess-plan/1", "dialect": "eess", "op": "rule", "cwd": str(REPO), "plan": plan}
        answer = said(self.engine.judge_with(json.dumps(request), host))
        self.assertEqual(answer, {"judged": True, "violations": [{"host": 0, "to": 2}], "evidence": {"examined": 2}})

    def test_texts_are_handed_beside_a_request_with_and_without_functions(self) -> None:
        text = "f(1); a.b(c)\n"

        def request(written: object) -> str:
            node = {"file": "/t/0.ts", "text": written, "kind": "SourceFile", "start": 0, "end": 1}
            asked = {"dialect": "eess-ts", "cwd": "/", "op": "call", "function": "collectCallsOfFiles"}
            return json.dumps({"version": "eess-plan/1", **asked, "args": [[{"$node": node}]]})

        inside = self.engine.judge(request(text))
        self.assertIn("stdout", json.loads(inside))
        self.assertEqual(self.engine.judge_texts(request({"$text": 0}), [text]), inside)
        self.assertEqual(self.engine.judge_texts_with(request({"$text": 0}), [text], recorded_host), inside)
        # The functions are called where texts are handed too, and what one raises is raised.
        self.assertEqual(without_time(said(self.engine.judge_texts_with(NOTES, [], recorded_host))), self.alone)
        with self.assertRaises(ZeroDivisionError):
            self.engine.judge_texts_with(NOTES, [], lambda _: str(1 // 0))

    def test_a_function_runs_on_the_thread_that_asked_in_its_context(self) -> None:
        asked: contextvars.ContextVar[str] = contextvars.ContextVar("asked", default="nobody")
        asked.set("this test")
        seen: list[object] = []
        self.judged(lambda: seen.extend([threading.get_ident(), asked.get()]))
        self.assertEqual(seen, [threading.get_ident(), "this test"])

    # What a function raises.

    def test_what_a_function_raises_is_raised_as_it_was(self) -> None:
        class Mine(Exception):
            def __str__(self) -> str:
                raise AssertionError("nobody asks what it says")

        for raised in (Mine(), KeyboardInterrupt(), SystemExit(0), unittest.SkipTest("not today")):
            with self.subTest(type(raised).__name__):
                calls: list[str] = []

                def host(text: str, raised: BaseException = raised, calls: list[str] = calls) -> str:
                    calls.append(text)
                    raise raised

                with self.assertRaises(type(raised)) as caught:
                    self.engine.judge_with(NOTES, host)
                self.assertIs(caught.exception, raised)
                self.assertEqual(len(calls), 1)
                self.judged(lambda: None)

    def test_nothing_is_asked_after_a_function_raised(self) -> None:
        # A rule with two functions: the second is not called once the first has raised.
        case = next(c for c in RECORDED["cases"] if len(c["calls"]) > 1)
        calls = []

        def host(text: str) -> str:
            calls.append(text)
            raise LookupError(text)

        with self.assertRaises(LookupError):
            self.engine.judge_with(json.dumps(case["request"]), host)
        self.assertEqual(len(calls), 1)

    def test_a_function_that_answers_no_text_is_a_type_error(self) -> None:
        answers: list[Any] = [None, True, b"{}", {"values": []}]
        for answer in answers:
            with self.subTest(answer=answer), self.assertRaisesRegex(TypeError, type(answer).__name__):
                self.engine.judge_with(NOTES, lambda _, answer=answer: answer)  # type: ignore[misc]

    def test_ctrl_c_ends_a_function_and_the_engine_is_usable_after(self) -> None:
        def interrupted() -> None:
            os.kill(os.getpid(), signal.SIGINT)
            time.sleep(BOUND)

        with self.assertRaises(KeyboardInterrupt):
            noted(self.engine, interrupted)
        self.judged(lambda: None)

    # Requests made while a function runs.

    def test_a_function_judges_on_the_same_engine(self) -> None:
        inner: list[Any] = []
        self.judged(lambda: inner.append(noted(self.engine, lambda: inner.append(noted(self.engine)))))
        self.assertEqual([without_time(i) for i in inner], [self.alone, self.alone])

    def test_what_a_request_loaded_by_name_is_loaded_again_inside_a_function(self) -> None:
        # The second handle holds no corpus of that name: refused by name, never a pass.
        engine = eess_binding.Engine()
        inner: list[Any] = []

        def meanwhile() -> None:
            inner.append(noted(engine))
            engine.judge(CORPUS)
            inner.append(noted(engine))

        engine.judge(CORPUS)
        self.assertEqual(without_time(noted(engine, meanwhile)), self.alone)
        self.assertIs(inner[0]["judged"], False, inner[0])
        self.assertEqual(without_time(inner[1]), self.alone)

    def test_a_function_waits_for_a_thread_that_judges_on_the_same_engine(self) -> None:
        inner: list[Any] = []

        def meanwhile() -> None:
            started(lambda: inner.append(noted(self.engine))).join()

        self.judged(meanwhile)
        self.assertEqual([without_time(i) for i in inner], [self.alone])

    def test_a_function_waits_for_a_thread_of_another_dialect(self) -> None:
        # eess-py's engine judges on a thread of its own, started from the one that asks.
        names = ["sys_path", "builtin_module_names", "frozen_module_names", "frozen_package_names"]
        names += ["stdlib_module_names", "extension_suffixes", "meta_path_finders", "pth_import_lines"]
        environment: dict[str, list[Any]] = {"version_info": [3, 12, 0], **{name: [] for name in names}}
        request = {
            "version": "eess-plan/1",
            "dialect": "eess-py",
            "op": "facts",
            "cwd": str(REPO / "native/conformance/cases/py-resolve/fixture/tree"),
            "environment": environment,
            "files": ["root_a/app/core.py"],
        }
        alone = self.engine.judge(json.dumps(request))
        self.assertEqual(said(alone)["files"][0]["facts"]["variables"][0]["name"], "VALUE")
        inner: list[str] = []

        def meanwhile() -> None:
            inner.append(self.engine.judge(json.dumps(request)))
            started(lambda: inner.append(self.engine.judge(json.dumps(request)))).join()

        self.judged(meanwhile)
        self.assertEqual(inner, [alone, alone])

    def test_a_function_waits_for_threads_that_were_already_asking(self) -> None:
        # Threads that ask over and over, so that some wait for the engine when the function begins:
        # it ends only when each has been answered once more.
        stop = threading.Event()
        counts = [0] * 4

        def asks(n: int) -> None:
            while not stop.is_set():
                if noted(self.engine)["judged"]:
                    counts[n] += 1

        threads = [started(lambda n=n: asks(n)) for n in range(len(counts))]  # type: ignore[misc]

        def meanwhile() -> None:
            until = [n + 1 for n in counts]
            while any(n < least for n, least in zip(counts, until)):
                time.sleep(0.001)

        for _ in range(20):
            self.judged(meanwhile)
        stop.set()
        for thread in threads:
            thread.join()

    def test_two_threads_judge_at_once_each_with_its_own_functions(self) -> None:
        # Each function waits until the other's runs: neither request waits for the other to be judged.
        both = threading.Barrier(2)
        ran: dict[int, set[int]] = {0: set(), 1: set()}
        judged: dict[int, Any] = {}

        def work(n: int) -> None:
            def meanwhile() -> None:
                ran[n].add(threading.get_ident())
                both.wait()

            judged[n] = without_time(noted(self.engine, meanwhile))

        threads = [started(lambda n=n: work(n)) for n in (0, 1)]  # type: ignore[misc]
        idents = [thread.ident for thread in threads]
        for thread in threads:
            thread.join()
        self.assertEqual(judged, {0: self.alone, 1: self.alone})
        self.assertEqual([ran[0], ran[1]], [{idents[0]}, {idents[1]}])

    def test_an_engine_dropped_inside_a_function_answers_and_is_freed(self) -> None:
        held = {"engine": eess_binding.Engine()}
        gone = weakref.ref(held["engine"])
        held["engine"].judge(CORPUS)

        def host(text: str) -> str:
            del held["engine"]
            gc.collect()
            return recorded_host(text)

        self.assertEqual(without_time(said(held["engine"].judge_with(NOTES, host))), self.alone)
        self.assertIsNone(gone())

    def test_clear_inside_a_function_waits_for_nothing_and_clears(self) -> None:
        self.judged(self.engine.clear)
        self.assertIs(noted(self.engine)["judged"], False)
        inner: list[Any] = []
        self.engine.judge(CORPUS)
        self.judged(lambda: inner.append(noted(self.engine)))
        self.assertIs(inner[0]["judged"], False, "the second handle forgot it too")


if __name__ == "__main__":
    unittest.main()
