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

from eess_py import ArchRuleError, ArchWarning, Terminals, except_handlers, modules, project, stdlib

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


def no_stdlib(rule_id: str | None = ID) -> Terminals:
    rule = modules(project()).that().reside_in("app/**").should().not_import(stdlib())
    return rule if rule_id is None else rule.rule(id=rule_id)


def lines_found(rule: Terminals) -> list[int]:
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


def test_a_waiver_that_waives_nothing_is_the_kernels_notice(app: pathlib.Path) -> None:
    module(app, f"""
        # eess-exclude {ID}: os was imported here once
        X = 1
        import os
    """)
    notice = rf"Exclusion comment for '{ID}' at app/a\.py:1 suppressed nothing.*Remove it, or write it above"
    with pytest.warns(ArchWarning, match=notice):
        assert [f.line for f in no_stdlib().violations()] == [3]
    # `check()` raises it with the report, which holds every write of the terminal's.
    with pytest.raises(ArchRuleError, match=notice):
        no_stdlib().check()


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
    return subprocess.run([sys.executable, "-m", "eess_py", *args], cwd=folder, capture_output=True, text=True,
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


        def load(name):
            # eess-exclude {ID}: the name is one of the app's own, given by its caller
            return importlib.import_module(name)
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
