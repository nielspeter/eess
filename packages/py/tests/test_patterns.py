"""A waiver by a pattern (plan 0686, task 112): `.excluding(pattern(text, flags))`, an ECMAScript pattern in every language a
rule is written in (ADR-027 clause 4). It waives as a text does, by the kernel's rules for one that waives nothing and for
one that waives every finding; what Python's `re` reads otherwise is refused where it is written, with what to write."""

from __future__ import annotations

import json
import pathlib
import re
import subprocess
import sys
import warnings
from collections.abc import Callable
from typing import Any

import eess_binding
import pytest

import eess_py
from eess_py import ArchConfigError, ArchRuleError, EngineFault, ModulesRule, Pattern, files, modules, pattern, project, stdlib


@pytest.fixture
def app(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> pathlib.Path:
    """A project whose two modules each import the standard library once."""
    monkeypatch.chdir(tmp_path)
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    (tmp_path / "app").mkdir()
    (tmp_path / "app" / "orders.py").write_text("import os\n", encoding="utf-8")
    (tmp_path / "app" / "orders_pb2.py").write_text("import sys\n", encoding="utf-8")
    return tmp_path


def rule() -> ModulesRule:
    return modules(project()).that().reside_in("app/**").should().not_import(stdlib())


def left(judged: ModulesRule) -> list[str]:
    return sorted(pathlib.Path(finding.file).name for finding in judged.violations())


def test_a_pattern_waives_the_findings_it_matches_and_no_other(app: pathlib.Path) -> None:
    assert left(rule()) == ["orders.py", "orders_pb2.py"]
    # By the file, by the message and by the element, each as `re.search` would.
    assert left(rule().excluding(pattern(r"_pb2\.py$"))) == ["orders.py"]
    assert left(rule().excluding(pattern(r"^`import os` imports"))) == ["orders_pb2.py"]
    assert left(rule().excluding(pattern(r"^app\.orders$"))) == ["orders_pb2.py"]


def test_a_patterns_flag_is_read(app: pathlib.Path) -> None:
    assert left(rule().excluding(pattern(r"_PB2\.PY$", "i"))) == ["orders.py"]
    # Without it the pattern matches nothing, which is a finding of no file (ADR-028 clause 6).
    assert left(rule().excluding(pattern(r"_PB2\.PY$"))) == ["", "orders.py", "orders_pb2.py"]


def test_a_word_boundary_waives_more_than_pythons_as_the_docstring_says(app: pathlib.Path) -> None:
    (app / "app" / "\u00e9orders.py").write_text("import json\n", encoding="utf-8")
    text = r"\borders\.py$"
    assert re.search(text, "app/\u00e9orders.py") is None and re.search(text, "app/orders.py")
    assert left(rule().excluding(pattern(text))) == ["orders_pb2.py"]
    assert "waives a finding in `\u00e9orders.py` too" in str(pattern.__doc__)


def test_a_pattern_that_matches_nothing_is_a_finding_as_a_text_is(app: pathlib.Path) -> None:
    with pytest.raises(ArchRuleError, match=re.escape("""This exclusion excludes nothing: pattern("gone", "m") matches no finding of 'r'""")):
        rule().rule(id="r").excluding(pattern("gone", "m")).check()


def test_an_exclusion_that_is_silent_waives_as_any_does_and_may_waive_nothing(app: pathlib.Path) -> None:
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        why = "only one of the projects has it"
        silent: eess_py.SilentExclusion = eess_py.silent(pattern("gone"), why)
        assert left(rule().excluding(silent, eess_py.silent("gone.py", why))) == ["orders.py", "orders_pb2.py"]
        assert left(rule().excluding(eess_py.silent(pattern(r"_pb2\.py$"), why))) == ["orders.py"]


def test_a_pattern_that_waives_every_finding_is_the_kernels_finding(app: pathlib.Path) -> None:
    with pytest.raises(ArchRuleError) as failed:
        rule().rule(id="r").excluding(pattern(".")).check()
    [finding] = failed.value.violations
    assert "every finding" in finding.message or "all" in finding.message, finding.message
    rule().rule(id="r").excluding(pattern(".")).expect_all_excluded().check()


def test_a_pattern_is_written_as_every_host_writes_it() -> None:
    assert rule().excluding("app.a", pattern(r"\.py$", "i"), pattern("b")).plan()["chain"][-1] == {
        "name": "excluding",
        "args": ["app.a", {"regex": r"\.py$", "flags": "i"}, {"regex": "b", "flags": ""}],
    }
    assert repr(pattern(r"\.py$", "i")) == r"pattern('\\.py$', 'i')"


#: What an author of Python's patterns writes, and what the refusal says to write.
REFUSED: list[tuple[str, str, str]] = [
    (r"(?P<x>a)", "", "write `(?<x>`"),
    (r"(?i)a", "", "its flags stand beside the text"),
    (r"app\Z", "", "write `$` for the end of the text"),
    (r"\Aapp", "", "write `^` for the start of the text"),
    (r"\Aapp", "m", "write `^`, and leave out the flag `m`"),
    (r"app\Z", "im", "write `$`, and leave out the flag `m`"),
    (r"(a)?b\1", "", "write out what the group may hold"),
    (r"(?<x>a)\k<x>", "", "write out what the group may hold"),
    ("\bapp\b", "", "write the pattern as a raw text"),
    (r"a{,2}", "", "write `{0,2}`"),
    (r"[]a]", "", r"write `[\]`"),
    (r"a", "x", "ECMAScript has no flag `x`; a rule's pattern takes i, m, s, u and v"),
    (r"a", "g", "leave it out"),
    (r"(a", "", "is not read by the native engine"),
]


@pytest.mark.parametrize(("text", "flags", "says"), REFUSED)
def test_what_python_reads_otherwise_is_refused_where_it_is_written(text: str, flags: str, says: str) -> None:
    with pytest.raises(ArchConfigError) as refused:
        pattern(text, flags)
    # The pattern is named first, then why; one that no engine reads is said in one sentence (bug 0865).
    named = f"pattern /{text}/{flags}"
    assert str(refused.value).startswith((f"{named}: ", f"{named} is not read by the native engine: ")), str(refused.value)
    assert says in str(refused.value), str(refused.value)
    assert refused.value.reason == "pattern-not-read"


def test_a_compiled_pattern_and_its_flags_are_refused_with_the_pattern_to_write() -> None:
    refused: list[tuple[Callable[[], Any], str]] = [
        (lambda: rule().excluding(re.compile(r"_PB2\.py$", re.IGNORECASE)),  # type: ignore[arg-type]
         r'write `pattern(r"_PB2\.py$", "i")`'),
        (lambda: pattern(re.compile("a")), 'write `pattern(r"a")`'),  # type: ignore[arg-type]
        (lambda: pattern("a", re.IGNORECASE | re.DOTALL), 'write `pattern(r"a", "is")`'),  # type: ignore[arg-type]
        (lambda: pattern(re.compile("a  # b", re.VERBOSE)), "without the spaces and comments"),  # type: ignore[arg-type]
        (lambda: pattern(re.compile('"a')), """write `pattern('"a')`"""),  # type: ignore[arg-type]
        # What it says to write is asked of the kernel first, which says what is to be written otherwise in it.
        (lambda: pattern(re.compile(r"(?P<x>a)\Z", re.I | re.M)),  # type: ignore[arg-type]
         r'write `pattern(r"(?P<x>a)\Z", "im")`, and in it, what this says: pattern /(?P<x>a)\Z/im: ECMAScript has no `(?P<x>`: write `(?<x>`'),
        (lambda: rule().excluding(re.compile("(?i)a")),  # type: ignore[arg-type]
         """write `pattern(r"(?i)a", "i")`, and in it, what this says: pattern /(?i)a/i: ECMAScript has no `(?i)`"""),
        (lambda: pattern(re.compile(b"a")), "a pattern of bytes"),  # type: ignore[arg-type]
        (lambda: pattern(b"a"), "was given bytes"),  # type: ignore[arg-type]
        (lambda: pattern("a", ["i"]), "was given list"),  # type: ignore[arg-type]
    ]
    for write, says in refused:
        with pytest.raises(TypeError) as raised:
            write()
        assert says in str(raised.value), str(raised.value)


def test_a_pattern_is_not_taken_where_none_is_read(app: pathlib.Path) -> None:
    with pytest.raises(eess_py.Refused, match="takes one glob"):
        modules(project()).that().reside_in(pattern("app")).should().not_import(files("b")).check()  # type: ignore[arg-type]


@pytest.mark.parametrize(("said", "raised"), [
    ({"declined": "bad-plan", "detail": "no such function"}, eess_py.Refused), ({"fault": "panic", "detail": "no such function"}, EngineFault)])
def test_a_check_that_could_not_be_made_is_no_pass(monkeypatch: pytest.MonkeyPatch, said: dict[str, str], raised: type[Exception]) -> None:
    # A binding from before the kernel's function, or one that faulted: the pattern is not known to be read.
    monkeypatch.setattr(eess_binding, "judge", lambda request: json.dumps(said))
    with pytest.raises(raised, match="no such function"):
        Pattern("a")


def test_eess_check_names_the_pattern_a_rule_file_could_not_write(app: pathlib.Path) -> None:
    (app / "arch_rules.py").write_text(
        "from eess_py import modules, pattern, project, stdlib\n"
        'RULES = [modules(project()).should().not_import(stdlib()).excluding(pattern(r"(?i)_PB2"))]\n', encoding="utf-8")
    ran = subprocess.run([sys.executable, "-m", "eess", "check", "arch_rules.py"], cwd=app, capture_output=True, text=True)
    assert ran.returncode != 0
    assert "pattern /(?i)_PB2/: ECMAScript has no `(?i)`" in ran.stdout + ran.stderr, ran.stdout + ran.stderr
