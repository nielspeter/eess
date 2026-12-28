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

import eess_binding
import pytest

from eess_py import ArchRuleError, ArchWarning, Rule, except_handlers, modules, pattern, project, stdlib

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
    assert lines_found(no_stdlib()) == [3]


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


def test_a_waiver_that_waives_nothing_beside_a_finding_is_the_finding_and_no_longer_a_notice(app: pathlib.Path) -> None:
    """Until ADR-028 this was the kernel's notice on stderr ("Exclusion comment for … suppressed nothing"), said only
    where the rule had a finding in the file. It is the same finding as in a clean file now, on the receipt, and the
    notice is not said beside it: one message for one comment."""
    module(app, f"""
        # eess-exclude {ID}: os was imported here once
        X = 1
        import os
    """)
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        found = no_stdlib().violations()
    assert [f.line for f in found] == [3] and [f.line for f in found.stale_waivers] == [1]
    # `check()` raises for the import, and its report holds the warning, which every write of the terminal's is in.
    with pytest.raises(ArchRuleError, match=r"(?s)waives nothing.*app/a\.py:1") as failed:
        no_stdlib().check()
    assert "suppressed nothing" not in str(failed.value) and [f.line for f in failed.value.violations] == [3]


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
# the file, a warning on the receipt until the major, written by the doors that emit.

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
    """Each stale waiver on the receipt of `rule.violations()`, by its file under the project and its line; nothing
    may be written at that door."""
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        found = rule.violations()
    return [(os.path.relpath(f.file), f.line) for f in found.stale_waivers]


def test_a_waiver_over_nothing_in_a_clean_file_rides_the_receipt_and_is_no_element_of_it(app: pathlib.Path) -> None:
    left_over(app)
    with warnings.catch_warnings():
        warnings.simplefilter("error")  # `.violations()` writes nothing: its caller owns what is said (ADR-008)
        found = no_stdlib().violations()
    assert list(found) == [] and len(found) == 0 and found.examined == 1, found
    [stale] = found.stale_waivers
    assert (os.path.relpath(stale.file), stale.line, stale.rule_id, stale.severity) == ("app/a.py", 1, ID, "warn"), stale
    assert "bypassFilters" not in stale.data, stale.data
    # The three ways a waiver comes to waive nothing, for the kernel cannot tell them apart.
    for way in ("is gone", "no longer on the line above it", "does not judge this file"):
        assert way in stale.message, stale.message
    assert stale.suggestion is not None and "Remove the comment" in stale.suggestion, stale.suggestion


def test_check_and_warn_write_it_as_a_warning_and_pass(app: pathlib.Path) -> None:
    left_over(app)
    said = rf"(?s){STALE}.*app/a\.py:1"
    with pytest.warns(ArchWarning, match=said):
        no_stdlib().check()
    with pytest.warns(ArchWarning, match=said):
        no_stdlib().warn()


def test_every_file_of_the_project_is_read_and_not_only_what_the_rule_selects(app: pathlib.Path) -> None:
    """Two clean files, one of which the rule's selectors do not choose: a source that names only the first, or only
    what was selected, says one."""
    left_over(app)
    (app / "tools").mkdir()
    (app / "tools" / "b.py").write_text(f"# eess-exclude {ID}: the tools may\nimport os\n", encoding="utf-8")
    left_over(app, "c.py")
    assert stale_of(no_stdlib()) == [("app/a.py", 1), ("app/c.py", 1), ("tools/b.py", 1)]


def test_a_violation_then_under_it_is_waived_as_today_and_the_comment_is_no_longer_stale(app: pathlib.Path) -> None:
    module(app, f"""
        # eess-exclude {ID}: os was imported here once
        import os
    """)
    assert stale_of(no_stdlib()) == [] and lines_found(no_stdlib()) == []


def test_a_block_waiver_over_nothing_is_one_finding_at_its_start(app: pathlib.Path) -> None:
    module(app, f"""
        X = 1
        # eess-exclude-start {ID}: os was imported in here once
        Y = 2
        # eess-exclude-end
    """)
    assert stale_of(no_stdlib()) == [("app/a.py", 2)]
    module(app, f"""
        X = 1
        # eess-exclude-start {ID}: os was imported in here once
        import os
        # eess-exclude-end
    """)
    assert stale_of(no_stdlib()) == [] and lines_found(no_stdlib()) == []


@pytest.mark.parametrize("way", ["the finding is gone", "the comment is a line away", "the rule does not judge the file"])
def test_removing_the_comment_clears_it_whichever_way_it_came_to_waive_nothing(app: pathlib.Path, way: str) -> None:
    comment = f"# eess-exclude {ID}: os was imported here once\n"
    folder, rest, found = {
        "the finding is gone": ("app", "X = 1\n", []),
        "the comment is a line away": ("app", "X = 1\nimport os\n", [3]),
        "the rule does not judge the file": ("tools", "import os\n", []),
    }[way]
    (app / folder).mkdir(exist_ok=True)
    module(app, "Y = 2\n", name="kept.py")  # the rule always has a module to examine
    (app / folder / "a.py").write_text(comment + rest, encoding="utf-8")
    rule = no_stdlib()
    assert stale_of(rule) == [(f"{folder}/a.py", 1)]
    assert [f.line for f in rule.violations()] == found
    (app / folder / "a.py").write_text(rest, encoding="utf-8")
    rule.project.clear()
    assert stale_of(rule) == []


def test_a_waiver_with_no_reason_over_nothing_in_a_clean_file_is_the_warning_and_a_violation_under_it_todays_error(app: pathlib.Path) -> None:
    module(app, f"""
        # eess-exclude {ID}
        X = 1
    """)
    assert stale_of(no_stdlib()) == [("app/a.py", 1)] and lines_found(no_stdlib()) == []
    module(app, f"""
        # eess-exclude {ID}
        import os
    """)
    with pytest.raises(ArchRuleError, match="This exclusion states no reason"):
        no_stdlib().check()


def test_nothing_the_author_writes_removes_it_but_removing_the_comment(app: pathlib.Path) -> None:
    """An exclusion that is there and removes a finding, a waiver over the comment's own line: the finding stays on
    the receipt of `.violations()` and in what `.check()` writes, where a terminal that dropped the evidence with a
    filtered list would lose it."""
    left_over(app)
    module(app, "import os\n", name="b.py")
    excluding = no_stdlib().excluding(pattern(r"b\.py$")).expect_all_excluded()
    assert list(excluding.violations()) == [] and stale_of(excluding) == [("app/a.py", 1)]
    with pytest.warns(ArchWarning, match=rf"(?s){STALE}.*app/a\.py:1"):
        excluding.check()
    # An exclusion that names the stale finding itself removes nothing of it.
    by_name = no_stdlib().excluding(pattern(r"a\.py"), pattern(r"b\.py$")).expect_all_excluded()
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")  # the notice of an exclusion that matched nothing is not this test's
        assert [(os.path.relpath(f.file), f.line) for f in by_name.violations().stale_waivers] == [("app/a.py", 1)]
    # A waiver written above the comment waives nothing either, and is a second one.
    module(app, f"""
        # eess-exclude {ID}: the comment under this one is meant
        # eess-exclude {ID}: os was imported here once
        X = 1
    """)
    assert stale_of(no_stdlib().excluding(pattern(r"b\.py$")).expect_all_excluded()) == [("app/a.py", 1), ("app/a.py", 2)]


@pytest.mark.parametrize("format", ["terminal", "json", "github"])
def test_eess_check_reports_it_as_a_warning_and_exits_zero(app: pathlib.Path, format: str) -> None:
    (app / "arch_rules.py").write_text(textwrap.dedent(RULE_FILE), encoding="utf-8")
    left_over(app)
    ran = eess(app, "check", "--format", format, "arch_rules.py")
    out = ran.stdout + ran.stderr
    assert ran.returncode == 0, out
    if format == "json":
        report = json.loads(ran.stdout)
        [found] = report["violations"]
        assert (found["severity"], found["ruleId"], found["line"]) == ("warn", ID, 1), found
        assert (report["summary"]["warnings"], report["summary"]["errors"]) == (1, 0), report["summary"]
    elif format == "github":
        assert "::warning " in ran.stdout and "app/a.py" in ran.stdout and "line=1" in ran.stdout, out
        assert "::error" not in ran.stdout, out
    else:
        assert STALE in out and "app/a.py:1" in out and "0 failing · 1 warning" in out, out


@pytest.mark.parametrize("format", ["terminal", "json", "github"])
def test_a_rule_files_own_check_under_a_run_writes_nothing_and_the_run_reports_it_once(app: pathlib.Path, format: str) -> None:
    (app / "arch_rules.py").write_text(textwrap.dedent(RULE_FILE) + "RULES[0].check()\n", encoding="utf-8")
    left_over(app)
    ran = eess(app, "check", "--format", format, "arch_rules.py")
    out = ran.stdout + ran.stderr
    assert ran.returncode == 0 and out.count(STALE) == 1, out
    assert "ArchWarning" not in out, out


def test_eess_baseline_writes_no_entry_for_it_and_a_baseline_does_not_hold_it_back(app: pathlib.Path) -> None:
    (app / "arch_rules.py").write_text(textwrap.dedent(RULE_FILE), encoding="utf-8")
    left_over(app)
    module(app, "import os\n", name="b.py")
    ran = eess(app, "baseline", "arch_rules.py", "--output", "known.json")
    assert ran.returncode == 0, ran.stdout + ran.stderr
    known = json.loads((app / "known.json").read_text(encoding="utf-8"))
    assert [(entry["file"], entry["line"]) for entry in known["violations"]] == [("app/b.py", 1)], known
    # The baseline is there and holds a finding back; the stale waiver is still said, and the run still passes.
    ran = eess(app, "check", "--format", "json", "--baseline", "known.json", "arch_rules.py")
    assert ran.returncode == 0, ran.stdout + ran.stderr
    report = json.loads(ran.stdout)
    assert [(v["severity"], v["line"], os.path.basename(v["file"])) for v in report["violations"]] == [("warn", 1, "a.py")], report


def test_pytest_shows_it_beside_a_passing_test_at_its_default_options(app: pathlib.Path) -> None:
    """The door an adopter of eess-py is told to use (`rules_test()`): pytest captures what a passing test writes and
    shows none of it, so the finding is said as a warning, which pytest lists and counts."""
    (app / "arch_rules.py").write_text(textwrap.dedent(RULE_FILE), encoding="utf-8")
    (app / "test_arch.py").write_text("from arch_rules import RULES\nfrom eess_py import rules_test\n\ntest_architecture = rules_test(RULES)\n", encoding="utf-8")
    left_over(app)
    ran = subprocess.run([sys.executable, "-m", "pytest", "-p", "no:cacheprovider", "test_arch.py"], cwd=app, capture_output=True, text=True,
                         env={"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "NO_COLOR": "1"})
    assert ran.returncode == 0, ran.stdout + ran.stderr
    summary = ran.stdout.partition("warnings summary")[2]
    assert STALE in summary and "app/a.py:1" in summary and "1 passed, 1 warning" in ran.stdout, ran.stdout
