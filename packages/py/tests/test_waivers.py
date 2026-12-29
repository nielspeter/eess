"""Waivers (plan 0686, task 44): `# eess-exclude <id>: <why>` waives the finding of the rule with that id on
the next line, `# eess-exclude-start <id>: <why>` to `# eess-exclude-end` the lines between, as `//` does in
every other dialect, read by the kernel's one parser (ADR-012) from the comments the project's read holds, as
Python's tokens give them: what a string, a docstring, an f-string or a `bytes` literal holds is no comment and
waives nothing. A waiver with no reason, one that waives nothing and one for a rule with no id are said as the
kernel says them for every dialect. Judged through the installed `eess-binding`, by `rule.check()` and by
`eess check`."""

from __future__ import annotations

import json
import os
import pathlib
import subprocess
import sys
import textwrap
import warnings
from collections.abc import Callable
from typing import Any

import eess_binding
import pytest

from eess_py import ArchRuleError, ArchWarning, Rule, except_handlers, modules, modules_named, pattern, project, silent, stdlib

ID = "app/no-stdlib"


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


@pytest.fixture
def app(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> pathlib.Path:
    """An empty project, run from its folder: each test writes its module."""
    (tmp_path / "app").mkdir()
    monkeypatch.chdir(tmp_path)
    return tmp_path


def module(app: pathlib.Path, text: str, name: str = "a.py") -> None:
    (app / "app" / name).write_text(textwrap.dedent(text).lstrip("\n"), encoding="utf-8")


def no_stdlib(rule_id: str | None = ID) -> Rule:
    rule = modules(project()).that().reside_in("app/**").should().not_import(stdlib())
    return rule if rule_id is None else rule.rule(id=rule_id)


def lines_found(rule: Rule) -> list[int]:
    """The lines of the findings `rule.check()` raises, none where it passes."""
    try:
        rule.check()
    except ArchRuleError as failed:
        return [found.line for found in failed.violations]
    return []


def test_a_waiver_on_the_line_above_a_finding_waives_it(app: pathlib.Path) -> None:
    module(app, f"""
        # eess-exclude {ID}: os is the one module of the standard library the app may use
        import os
        import sys
    """)
    assert lines_found(no_stdlib()) == [3]
    found = no_stdlib().violations()
    assert [f.line for f in found] == [3] and found.examined == 1


def test_a_waiver_beside_code_waives_the_next_line_as_a_slash_comment_does(app: pathlib.Path) -> None:
    module(app, f"""
        X = 1  # eess-exclude {ID}: waives line 2, never its own
        import os
        import sys  # eess-exclude {ID}: this one waives nothing on line 3
    """)
    # The import on line 3 stands, and the comment beside it is a finding of its own: it waives nothing (ADR-028).
    assert [(f.line, STALE in f.message) for f in no_stdlib().violations()] == [(3, False), (3, True)]


@pytest.mark.parametrize("holder", [
    pytest.param(f'X = "# eess-exclude {ID}: in a string"\n', id="string"),
    pytest.param(f'"""A docstring.\n# eess-exclude {ID}: in a docstring"""\n', id="docstring"),
    pytest.param(f'V = 1\nY = f"""{{V}}\n# eess-exclude {ID}: in an f-string"""\n', id="f-string"),
    pytest.param(f'Z = b"""\n# eess-exclude {ID}: in bytes"""\n', id="bytes"),
    pytest.param(f'R = rb"""\n# eess-exclude-start {ID}: a region in raw bytes"""\nimport sys\n# eess-exclude-end\n',
                 id="region-opened-in-bytes"),
])
def test_what_a_literal_holds_is_no_waiver(app: pathlib.Path, holder: str) -> None:
    (app / "app" / "a.py").write_text(holder + "import os\n", encoding="utf-8")
    found = lines_found(no_stdlib())
    assert found and found[-1] == holder.count("\n") + 1, found


def test_the_forms_the_kernel_reads_for_every_dialect_are_read_in_a_hash_comment(app: pathlib.Path) -> None:
    module(app, f"""
        #eess-exclude other/rule, {ID}: two ids, one reason
        import os
        # eess-exclude-start {ID}: a region
        import sys
        import json
        # eess-exclude-end
        import re
    """)
    assert lines_found(no_stdlib()) == [7]


def test_a_waiver_for_another_rules_id_waives_nothing(app: pathlib.Path) -> None:
    module(app, """
        # eess-exclude other/rule: not this rule's
        import os
    """)
    assert lines_found(no_stdlib()) == [2]


def test_a_waiver_with_no_reason_is_a_finding_that_says_to_give_one_in_pythons_form(app: pathlib.Path) -> None:
    module(app, f"""
        # eess-exclude {ID}
        import os
    """)
    with pytest.raises(ArchRuleError) as failed:
        no_stdlib().check()
    [found] = failed.value.violations
    assert (found.line, found.rule_id) == (1, ID), found
    assert found.message.startswith("This exclusion states no reason"), found.message
    assert found.suggestion is not None and found.suggestion.startswith(f"Add a reason: # eess-exclude {ID}: <why>."), found
    # No warning lowers it (the kernel's rule for every dialect).
    with pytest.raises(ArchRuleError, match="This exclusion states no reason"):
        no_stdlib().warn()


def test_a_waiver_with_no_reason_is_the_finding_of_the_rule_it_names_alone(app: pathlib.Path) -> None:
    """Bug 0815, in a `#` comment: another rule's waiver was this rule's finding, whose fix, followed as
    written, waived this rule's own finding of the line below."""
    module(app, """
        # eess-exclude other/rule
        import os
    """)
    [found] = no_stdlib().violations()
    assert (found.line, found.rule_id) == (2, ID), found
    assert "Add a reason" not in (found.suggestion or ""), found


def test_a_waiver_that_waives_nothing_beside_a_finding_is_a_finding_and_no_longer_a_notice(app: pathlib.Path) -> None:
    """Until ADR-028 this was the kernel's notice on stderr ("Exclusion comment for … suppressed nothing"), said only
    where the rule had a finding in the file. It is a finding of the rule now, an error like the import's, and the
    notice is said nowhere."""
    module(app, f"""
        # eess-exclude {ID}: os was imported here once
        X = 1
        import os
    """)
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        found = no_stdlib().violations()
    assert [(f.line, STALE in f.message) for f in found] == [(3, False), (1, True)]
    with pytest.raises(ArchRuleError, match=r"(?s)waives nothing.*app/a\.py:1") as failed:
        no_stdlib().check()
    assert "suppressed nothing" not in str(failed.value) and [f.line for f in failed.value.violations] == [3, 1]


def test_a_rule_with_no_id_says_no_waiver_can_apply_to_it(app: pathlib.Path) -> None:
    module(app, f"""
        # eess-exclude {ID}: meant for a rule that has no id
        import os
    """)
    rule = no_stdlib(None)
    with pytest.warns(ArchWarning, match="declares no id, so no exclusion comment can apply to it"):
        found = rule.violations()
    assert [f.line for f in found] == [2]


def test_a_silent_handler_that_is_meant_is_waived_as_its_fix_says(app: pathlib.Path) -> None:
    module(app, """
        def best_effort(path):
            try:
                os.remove(path)
            except Exception:
                pass
    """)
    rule = except_handlers(project()).that().reside_in("app/**").should().not_be_silent().rule(id="app/not-silent")
    with pytest.raises(ArchRuleError) as failed:
        rule.check()
    [found] = failed.value.violations
    assert found.suggestion is not None and "or waive it and say why" in found.suggestion, found.suggestion
    # The remedy followed as it is written, on the line above the finding's.
    lines = (app / "app" / "a.py").read_text(encoding="utf-8").splitlines()
    lines.insert(found.line - 1, "    # eess-exclude app/not-silent: a file already gone is what we want")
    (app / "app" / "a.py").write_text("\n".join(lines) + "\n", encoding="utf-8")
    rule.project.clear()
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        rule.check()


def eess(folder: pathlib.Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run([sys.executable, "-m", "eess", *args], cwd=folder, capture_output=True, text=True,
                          env={"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "NO_COLOR": "1"})


def test_eess_check_honours_a_waiver_and_reports_one_with_no_reason(app: pathlib.Path) -> None:
    (app / "arch_rules.py").write_text(textwrap.dedent(f'''
        from eess_py import modules, project, stdlib
        RULES = [modules(project()).that().reside_in("app/**").should().not_import(stdlib()).rule(id="{ID}")]
    '''), encoding="utf-8")
    module(app, f"""
        # eess-exclude {ID}: os is the one module of the standard library the app may use
        import os
    """)
    ran = eess(app, "check", "--format", "terminal", "arch_rules.py")
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "0 failing" in ran.stderr, ran.stderr
    module(app, f"""
        # eess-exclude {ID}
        import os
    """)
    ran = eess(app, "check", "--format", "terminal", "arch_rules.py")
    out = ran.stdout + ran.stderr
    assert ran.returncode == 1 and "This exclusion states no reason" in out and f"# eess-exclude {ID}: <why>" in out, out


def test_a_waiver_answers_no_cause_which_says_so(app: pathlib.Path) -> None:
    """What a rule cannot judge is a finding nothing suppresses (ADR-021), a waiver no more than `.warn()`."""
    module(app, f"""
        import importlib


        def load():
            # eess-exclude {ID}: it is there where the app runs
            from ..... import far
    """)
    with pytest.raises(ArchRuleError) as failed:
        no_stdlib().check()
    assert [f.line for f in failed.value.violations] == [1, 6], failed.value.violations
    cause = failed.value.violations[1]
    assert cause.suggestion is not None and cause.suggestion.endswith(" No waiver applies to this."), cause.suggestion


def test_a_waiver_in_one_file_waives_nothing_in_another(app: pathlib.Path) -> None:
    """A file's waivers are its own: each held file's comments are named by that file, so the kernel's check of a
    waiver's file against the finding's refuses another file's (the enforcement review of #398, its 1)."""
    module(app, f"""
        # eess-exclude {ID}: a's own import
        import os
    """)
    module(app, "X = 1\nimport os\n", name="b.py")
    module(app, f"""
        # eess-exclude {ID}: c's own import
        import os
    """, name="c.py")
    with pytest.raises(ArchRuleError) as failed:
        no_stdlib().check()
    assert [(os.path.basename(f.file), f.line) for f in failed.value.violations] == [("b.py", 2)]


def test_eess_check_counts_what_comments_waived(app: pathlib.Path) -> None:
    """A run that a comment kept green says so, as eess-ts's command does: in the JSON report's `commentSuppressed`,
    and beside the summary on the terminal (the enforcement review of #398, its 2)."""
    (app / "arch_rules.py").write_text(textwrap.dedent(f'''
        from eess_py import modules, project, stdlib
        RULES = [modules(project()).that().reside_in("app/**").should().not_import(stdlib()).rule(id="{ID}")]
    '''), encoding="utf-8")
    module(app, f"""
        # eess-exclude {ID}: os is the one module of the standard library the app may use
        import os
    """)
    ran = eess(app, "check", "--format", "json", "arch_rules.py")
    assert ran.returncode == 0, ran.stdout + ran.stderr
    report = json.loads(ran.stdout)
    assert report["commentSuppressed"] == [{"ruleId": ID, "file": str(app / "app" / "a.py"), "line": 2}], report
    ran = eess(app, "check", "--format", "terminal", "arch_rules.py")
    assert ran.returncode == 0 and "1 finding suppressed by inline" in ran.stderr and f"  - {ID} in app/a.py:2\n" in ran.stderr, ran.stderr


# A waiver that waives nothing (ADR-028, plan 1094): a finding of the rule it names wherever the rule's project read
# the file, an error at every door, which nothing removes but removing the comment.

RULE_FILE = f'''
    from eess_py import modules, project, stdlib
    RULES = [modules(project()).that().reside_in("app/**").should().not_import(stdlib()).rule(id="{ID}")]
'''
STALE = "waives nothing"


def left_over(app: pathlib.Path, name: str = "a.py") -> None:
    """Case A: a waiver with a reason over a line the rule finds nothing on, in a file where it has no finding."""
    module(app, f"""
        # eess-exclude {ID}: os was imported here once
        X = 1
    """, name=name)


def stale_of(rule: Rule) -> list[tuple[str, int]]:
    """Each waiver that waives nothing among what `rule.violations()` finds, by its file under the project and its line."""
    return [(os.path.relpath(f.file), f.line) for f in rule.violations() if STALE in f.message]


def test_a_waiver_over_nothing_in_a_clean_file_is_a_finding_of_its_rule(app: pathlib.Path) -> None:
    left_over(app)
    found = no_stdlib().violations()
    assert found.examined == 1, found
    [stale] = found
    assert (os.path.relpath(stale.file), stale.line, stale.rule_id) == ("app/a.py", 1, ID), stale
    assert stale.data.get("bypassFilters") is True and stale.severity != "warn", stale.data
    # The three ways a waiver comes to waive nothing, for the kernel cannot tell them apart.
    for way in ("is gone", "no longer on the line above it", "does not judge this file"):
        assert way in stale.message, stale.message
    assert stale.suggestion is not None and stale.suggestion.startswith("Remove the comment"), stale.suggestion
    assert stale.suggestion.endswith(" No waiver applies to this."), stale.suggestion


def test_check_fails_for_it_and_warn_cannot_soften_it(app: pathlib.Path) -> None:
    left_over(app)
    said = rf"(?s){STALE}.*app/a\.py:1"
    with pytest.raises(ArchRuleError, match=said):
        no_stdlib().check()
    with pytest.raises(ArchRuleError, match=said):
        no_stdlib().warn()


def test_every_file_of_the_project_is_read_and_not_only_what_the_rule_selects(app: pathlib.Path) -> None:
    """Two clean files, one of which the rule's selectors do not choose: a source that names only the first, or only
    what was selected, says one."""
    left_over(app)
    (app / "tools").mkdir()
    (app / "tools" / "b.py").write_text(f"# eess-exclude {ID}: the tools may\nimport os\n", encoding="utf-8")
    left_over(app, "c.py")
    assert stale_of(no_stdlib()) == [("app/a.py", 1), ("app/c.py", 1), ("tools/b.py", 1)]


def test_the_files_read_for_it_are_those_the_project_takes_in(app: pathlib.Path) -> None:
    """The Python files under the project's root that `project()` does not leave out: not one that `ignore` names, and not
    one of a package beside the root, though a module of the project imports it (an import brings no file in)."""
    module(app, "import beside.kept\n")
    for folder, name in (("app/generated", "client.py"), ("beside", "kept.py")):
        (app / folder).mkdir()
        (app / folder / "__init__.py").write_text("", encoding="utf-8")
        (app / folder / name).write_text(f"# eess-exclude {ID}: it was here once\nX = 1\n", encoding="utf-8")

    def stale(**taken: Any) -> list[tuple[str, int]]:
        rule = modules(project(**taken)).that().reside_in("**").should().not_import(modules_named("sqlite3")).rule(id=ID)
        found = stale_of(rule)
        assert len(found) == len(rule.violations()), rule.violations()  # it judged: a rule that did not says none of them
        return found

    assert stale() == [("app/generated/client.py", 1), ("beside/kept.py", 1)]
    assert stale(ignore=["app/generated/**"]) == [("beside/kept.py", 1)]
    assert [line for _, line in stale(root="app", ignore=["generated/**"])] == []


def test_a_comment_that_waives_a_finding_is_no_finding(app: pathlib.Path) -> None:
    module(app, f"""
        # eess-exclude {ID}: os is the one module of the standard library the app may use
        import os
    """)
    assert list(no_stdlib().violations()) == [] and lines_found(no_stdlib()) == []


def test_a_block_waiver_over_nothing_is_one_finding_at_its_start(app: pathlib.Path) -> None:
    module(app, f"""
        X = 1
        # eess-exclude-start {ID}: os was imported in here once
        Y = 2
        # eess-exclude-end
    """)
    assert stale_of(no_stdlib()) == [("app/a.py", 2)] and len(no_stdlib().violations()) == 1
    module(app, f"""
        X = 1
        # eess-exclude-start {ID}: os was imported in here once
        import os
        # eess-exclude-end
    """)
    assert list(no_stdlib().violations()) == []


@pytest.mark.parametrize("way", ["the finding is gone", "the comment is a line away", "the rule does not judge the file"])
def test_removing_the_comment_clears_it_whichever_way_it_came_to_waive_nothing(app: pathlib.Path, way: str) -> None:
    comment = f"# eess-exclude {ID}: os was imported here once\n"
    folder, rest, others = {
        "the finding is gone": ("app", "X = 1\n", []),
        "the comment is a line away": ("app", "X = 1\nimport os\n", [3]),
        "the rule does not judge the file": ("tools", "import os\n", []),
    }[way]
    (app / folder).mkdir(exist_ok=True)
    module(app, "Y = 2\n", name="kept.py")  # the rule always has a module to examine
    (app / folder / "a.py").write_text(comment + rest, encoding="utf-8")
    rule = no_stdlib()
    assert stale_of(rule) == [(f"{folder}/a.py", 1)]
    assert [f.line for f in rule.violations() if STALE not in f.message] == others
    (app / folder / "a.py").write_text(rest, encoding="utf-8")
    rule.project.clear()
    # The comment gone, what is left is what the rule found beside it, one line up.
    assert stale_of(rule) == [] and [f.line for f in rule.violations()] == [line - 1 for line in others]


def test_a_waiver_with_no_reason_that_waives_nothing_is_said_once_and_one_over_a_finding_says_to_give_a_reason(app: pathlib.Path) -> None:
    """One error for one comment: a waiver with no reason that waives nothing is the waiver that waives nothing, in a
    clean file and beside a finding alike. "It is silently suppressing a real finding" was said of it and was false."""
    module(app, f"""
        # eess-exclude {ID}
        X = 1
    """)
    [only] = no_stdlib().violations()
    assert STALE in only.message and only.line == 1
    module(app, f"""
        # eess-exclude {ID}
        X = 1
        import os
    """)
    found = no_stdlib().violations()
    assert [(f.line, STALE in f.message) for f in found] == [(3, False), (1, True)]
    assert all("states no reason" not in f.message for f in found)
    module(app, f"""
        # eess-exclude {ID}
        import os
    """)
    with pytest.raises(ArchRuleError, match="This exclusion states no reason"):
        no_stdlib().check()


def test_nothing_the_author_writes_removes_it_but_removing_the_comment(app: pathlib.Path) -> None:
    """An exclusion that is there and removes a finding, one that names the comment's own file, a waiver over the
    comment's own line: the finding stays, at `.violations()` and at `.check()`."""
    left_over(app)
    module(app, "import os\n", name="b.py")
    excluding = no_stdlib().excluding(pattern(r"b\.py$")).expect_all_excluded()
    assert stale_of(excluding) == [("app/a.py", 1)] and len(excluding.violations()) == 1
    with pytest.raises(ArchRuleError, match=rf"(?s){STALE}.*app/a\.py:1"):
        excluding.check()
    # Two that match no finding of the rule, which would be findings of their own but for `silent()` (ADR-028 clause 6).
    named = [silent(pattern(text), "that it matches nothing is what is asked here") for text in (r"a\.py", STALE)]
    by_name = no_stdlib().excluding(*named, pattern(r"b\.py$")).expect_all_excluded()
    assert stale_of(by_name) == [("app/a.py", 1)]
    # A waiver written above the comment waives nothing either, and is a second one.
    module(app, f"""
        # eess-exclude {ID}: the comment under this one is meant
        # eess-exclude {ID}: os was imported here once
        X = 1
    """)
    assert stale_of(no_stdlib().excluding(pattern(r"b\.py$")).expect_all_excluded()) == [("app/a.py", 1), ("app/a.py", 2)]


@pytest.mark.parametrize("format", ["terminal", "json", "github"])
def test_eess_check_fails_for_it_in_every_format(app: pathlib.Path, format: str) -> None:
    (app / "arch_rules.py").write_text(textwrap.dedent(RULE_FILE), encoding="utf-8")
    left_over(app)
    ran = eess(app, "check", "--format", format, "arch_rules.py")
    out = ran.stdout + ran.stderr
    assert ran.returncode == 1, out
    if format == "json":
        report = json.loads(ran.stdout)
        [found] = report["violations"]
        assert (found["severity"], found["ruleId"], found["line"]) == ("error", ID, 1), found
        assert (report["summary"]["warnings"], report["summary"]["errors"]) == (0, 1), report["summary"]
    elif format == "github":
        assert "::error " in ran.stdout and "app/a.py" in ran.stdout and "line=1" in ran.stdout, out
    else:
        assert STALE in out and "app/a.py:1" in out and "1 of 1 rule failing" in out, out


def test_eess_baseline_writes_no_entry_for_it_and_a_baseline_does_not_hold_it_back(app: pathlib.Path) -> None:
    (app / "arch_rules.py").write_text(textwrap.dedent(RULE_FILE), encoding="utf-8")
    left_over(app)
    module(app, "import os\n", name="b.py")
    eess(app, "baseline", "arch_rules.py", "--output", "known.json")
    known = json.loads((app / "known.json").read_text(encoding="utf-8"))
    assert [(entry["file"], entry["line"]) for entry in known["violations"]] == [("app/b.py", 1)], known
    # The baseline is there and holds the import back; the waiver that waives nothing still fails the run.
    ran = eess(app, "check", "--format", "json", "--baseline", "known.json", "arch_rules.py")
    assert ran.returncode == 1, ran.stdout + ran.stderr
    report = json.loads(ran.stdout)
    assert [(v["line"], os.path.basename(v["file"]), STALE in v["message"]) for v in report["violations"]] == [(1, "a.py", True)], report
    # With the comment removed the same baseline passes the run.
    module(app, "X = 1\n")
    ran = eess(app, "check", "--format", "json", "--baseline", "known.json", "arch_rules.py")
    assert ran.returncode == 0, ran.stdout + ran.stderr


# Two rules that hold one decision under one id, over folders apart: the waiver in `tools/` is the second one's.
SHARED = f'''
    from eess_py import modules, project, stdlib
    RULES = [modules(project()).that().reside_in(folder).should().not_import(stdlib()).rule(id="{ID}") for folder in ("app/**", "tools/**")]
'''


def test_a_waiver_that_a_rule_of_its_id_uses_is_in_use_wherever_the_whole_run_is_seen(app: pathlib.Path) -> None:
    """`eess check` and `eess baseline` end over every rule of the run: a waiver that one of them spent waives something,
    whatever another of its id finds under it. One that neither spent is one error, though both say it."""
    (app / "arch_rules.py").write_text(textwrap.dedent(SHARED), encoding="utf-8")
    module(app, "X = 1\n")
    (app / "tools").mkdir()
    (app / "tools" / "b.py").write_text(f"# eess-exclude {ID}: the tools may\nimport os\n", encoding="utf-8")
    ran = eess(app, "check", "--format", "terminal", "arch_rules.py")
    out = ran.stdout + ran.stderr
    assert ran.returncode == 0 and STALE not in out and "2 rules across 1 file · 0 failing" in out, out
    ran = eess(app, "baseline", "arch_rules.py", "--output", "known.json")
    assert ran.returncode == 0 and "could NOT be baselined" not in ran.stdout, ran.stdout + ran.stderr
    left_over(app)
    ran = eess(app, "check", "--format", "json", "arch_rules.py")
    report = json.loads(ran.stdout)
    assert ran.returncode == 1 and [(os.path.basename(v["file"]), v["line"]) for v in report["violations"]] == [("a.py", 1)], report
    ran = eess(app, "baseline", "arch_rules.py", "--output", "known.json")
    assert ran.returncode == 1 and "1 waiver comment(s) could NOT be baselined" in ran.stdout, ran.stdout + ran.stderr


def in_use_in_tools(app: pathlib.Path) -> None:
    """A waiver that the rule over `tools/` uses, and a module of `app/` for the rule over it to examine."""
    module(app, "X = 1\n")
    (app / "tools").mkdir()
    (app / "tools" / "b.py").write_text(f"# eess-exclude {ID}: the tools may\nimport os\n", encoding="utf-8")


def test_a_rule_that_did_not_judge_says_nothing_of_its_waivers(app: pathlib.Path) -> None:
    """A misspelt folder is the finding; the waiver the rule never reached is in use, and an author told to remove it would
    lose the reason it states. Mended, the rule judges, and says of its waivers what is so."""
    in_use_in_tools(app)
    def over(folder: str) -> Rule:
        return modules(project()).that().reside_in(folder).should().not_import(stdlib()).rule(id=ID)
    for ended in (over("toolz/**").check, over("toolz/**").warn):
        with pytest.raises(ArchRuleError) as failed:
            ended()
        assert len(failed.value.violations) == 1 and STALE not in failed.value.violations[0].message, failed.value.violations
    assert stale_of(over("tools/**")) == [] and stale_of(over("app/**")) == [("tools/b.py", 1)]


@pytest.mark.parametrize("holder", ["misspelt", "refused", "in a rule file that did not load"])
def test_none_is_said_at_a_runs_end_for_an_id_of_which_one_rule_did_not_judge(app: pathlib.Path, holder: str) -> None:
    """Two rules of one id: the first judges and finds nothing in `tools/`; the second, whose waiver it is, did not judge.
    `eess check` and `eess baseline` are red for that, and name no comment to remove; another id's is said as ever."""
    in_use_in_tools(app)
    module(app, "# eess-exclude app/other: nothing is under it\nY = 1\n", name="c.py")
    second = {
        "misspelt": f'modules(project()).that().reside_in("toolz/**").should().not_import(stdlib()).rule(id="{ID}")',
        "refused": f'modules(project()).that().reside_in("tools/**").should().not_import("..os").rule(id="{ID}")',
    }.get(holder)
    (app / "arch_rules.py").write_text(textwrap.dedent(f'''
        from eess_py import modules, project, stdlib
        RULES = [
            modules(project()).that().reside_in("app/**").should().not_import(stdlib()).rule(id="{ID}"),
            {f"{second}," if second else ""}
        ]
    '''), encoding="utf-8")
    files = ["arch_rules.py"]
    if second is None:
        (app / "more_rules.py").write_text("raise RuntimeError('no registry')\n", encoding="utf-8")
        files.append("more_rules.py")
    ran = eess(app, "check", "--format", "terminal", *files)
    assert ran.returncode == 1 and STALE not in ran.stdout + ran.stderr, ran.stdout + ran.stderr
    ran = eess(app, "baseline", *files, "--output", "known.json")
    assert ran.returncode == 1 and STALE not in ran.stdout + ran.stderr, ran.stdout + ran.stderr


def test_a_rule_file_that_a_waiver_over_nothing_stopped_says_so(app: pathlib.Path) -> None:
    """A rule file whose own `.check()` raised for the comment stopped there: the run names the comment, for it is what is
    to be mended, and not only that the file stopped."""
    left_over(app)
    (app / "arch_rules.py").write_text(textwrap.dedent(RULE_FILE) + "RULES[0].check()\n", encoding="utf-8")
    ran = eess(app, "check", "--format", "json", "arch_rules.py")
    found = [v["message"] for v in json.loads(ran.stdout)["violations"]]
    assert ran.returncode == 1 and [STALE in m for m in found] == [True, False] and "stopped at what is found above" in found[1], found


def test_eess_baseline_names_the_line_of_each_and_what_to_do(app: pathlib.Path) -> None:
    (app / "arch_rules.py").write_text(textwrap.dedent(RULE_FILE), encoding="utf-8")
    module(app, f"""
        # eess-exclude {ID}: os was imported here once
        X = 1
        # eess-exclude {ID}: sys was imported here once
        Y = 1
    """)
    ran = eess(app, "baseline", "arch_rules.py", "--output", "known.json")
    rows = [line for line in ran.stdout.splitlines() if line.startswith("  - ")]
    assert ran.returncode == 1 and len(rows) == len(set(rows)) == 2, ran.stdout
    assert "app/a.py:1: " in rows[0] and "app/a.py:3: " in rows[1] and ran.stdout.count("    Fix: Remove the comment") == 2, ran.stdout


def stale_at(ended: Callable[[], object]) -> list[tuple[str, int]]:
    """Each waiver that waives nothing among what `ended`, a rule's `check` or `warn`, throws for."""
    try:
        ended()
    except ArchRuleError as failed:
        assert all(STALE in f.message for f in failed.violations), failed.violations
        return [(os.path.relpath(f.file), f.line) for f in failed.violations]
    return []


def test_two_rules_of_one_id_over_one_file_each_checked_alone_say_what_to_do(app: pathlib.Path) -> None:
    """`.check()` sees one rule: over a file that both examine, the other rule's waiver waives nothing of this one, which is
    an error with a way out."""
    module(app, f"# eess-exclude {ID}: the tools may\nimport os\n")
    other = modules(project()).that().reside_in("app/**").should().not_import(modules_named("sqlite3")).rule(id=ID)
    assert stale_at(no_stdlib().check) == [] and stale_at(other.check) == [("app/a.py", 1)]
    [found] = other.violations()
    assert found.suggestion is not None
    ways = f"If another rule shares the id '{ID}' and this waiver is its, check the two together (one rule file under `eess check`), or give each an id of its own, or write an entry in the `.excluding(…)` of the rule that has the finding, in place of the comment."
    assert ways in found.suggestion, found.suggestion


TEN = "abcdefghij"


def ten_packages(app: pathlib.Path, waiver: str) -> list[Rule]:
    """Ten packages of one project, and a rule of one id for the folder of each; the third holds `waiver`."""
    for name in TEN:
        (app / "app" / name).mkdir(exist_ok=True)
        (app / "app" / name / "x.py").write_text("X = 1\n", encoding="utf-8")
    (app / "app" / "c" / "run.py").write_text(waiver, encoding="utf-8")
    taken = project()
    return [modules(taken).that().reside_in(f"app/{name}/**").should().not_import(stdlib()).rule(id=ID) for name in TEN]


def test_a_rule_checked_alone_speaks_of_the_files_it_examined_a_subject_in(app: pathlib.Path) -> None:
    """ADR-028 clause 7: a right waiver in one of ten packages is no error of the other nine, and one that waives nothing
    is its own rule's error alone. `violations()`, which a run is made of, by hand too, says every one."""
    in_use = f"# eess-exclude {ID}: this one may\nimport os\n"
    rules = ten_packages(app, in_use)
    assert [stale_at(rule.check) for rule in rules] == [stale_at(rule.warn) for rule in rules] == [[]] * 10
    assert [len(stale_of(rule)) for rule in rules] == [0 if name == "c" else 1 for name in TEN]
    rules = ten_packages(app, f"# eess-exclude {ID}: os was imported here once\nX = 1\n")
    assert [stale_at(rule.check) for rule in rules] == [[("app/c/run.py", 1)] if name == "c" else [] for name in TEN]


def test_what_a_rule_checked_alone_leaves_out_the_command_says(app: pathlib.Path) -> None:
    """A waiver where no rule has a subject: the rule's selection has moved away from it, and `rules_test()`, which ends
    each rule alone, passes over it. `eess check` reads every one."""
    (app / "arch_rules.py").write_text(textwrap.dedent(RULE_FILE), encoding="utf-8")
    module(app, "X = 1\n")
    (app / "tools").mkdir()
    left_over(app)
    os.replace(app / "app" / "a.py", app / "tools" / "a.py")
    module(app, "X = 1\n")
    assert stale_at(no_stdlib().check) == [] and stale_of(no_stdlib()) == [("tools/a.py", 1)]
    ran = eess(app, "check", "--format", "json", "arch_rules.py")
    assert ran.returncode == 1 and [os.path.basename(v["file"]) for v in json.loads(ran.stdout)["violations"]] == ["a.py"], ran.stdout


def test_pytest_fails_the_rules_test_and_names_the_comment(app: pathlib.Path) -> None:
    """The door an adopter of eess-py is told to use (`rules_test()`): the test of the rule fails, and what pytest
    prints at its default options names the comment's file and line and says what to do."""
    (app / "arch_rules.py").write_text(textwrap.dedent(RULE_FILE), encoding="utf-8")
    (app / "test_arch.py").write_text("from arch_rules import RULES\nfrom eess_py import rules_test\n\ntest_architecture = rules_test(RULES)\n", encoding="utf-8")
    left_over(app)
    run = [sys.executable, "-m", "pytest", "-p", "no:cacheprovider", "test_arch.py"]
    env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "NO_COLOR": "1"}
    ran = subprocess.run(run, cwd=app, capture_output=True, text=True, env=env)
    assert ran.returncode == 1 and "1 failed" in ran.stdout, ran.stdout + ran.stderr
    assert STALE in ran.stdout and "app/a.py:1" in ran.stdout and "Remove the comment" in ran.stdout, ran.stdout
    module(app, "X = 1\n")
    ran = subprocess.run(run, cwd=app, capture_output=True, text=True, env=env)
    assert ran.returncode == 0 and "1 passed" in ran.stdout, ran.stdout + ran.stderr
