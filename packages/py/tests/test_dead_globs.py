"""A dead glob whose text alone is why it matches nothing says so first, and what to write, as eess-md says it of a
corpus's glob (plan 0686, task 100): the kernel's one helper words both. Red through `rule.check()`, and green once the
glob is written as the finding says."""

from __future__ import annotations

import pathlib

import eess_binding
import pytest

from eess_py import ArchRuleError, functions, project


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


#: A glob, why its text can never match, and what the finding says to do.
AT_FAULT = [
    pytest.param("/src/**", "a leading `/` can never match a path relative to the project's root: write 'src/**'", id="a leading slash"),
    pytest.param("../x/**", "a `../` segment can never match a path under the project's root: "
                 "name a folder under it, or change the project's root", id="a parent segment"),
    pytest.param("src/./**", "a `./` segment after the first can never match a path: write 'src/**'", id="a dot segment"),
]


@pytest.mark.parametrize(("glob", "why"), AT_FAULT)
def test_a_dead_glob_whose_text_is_at_fault_says_what_to_write(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch,
                                                               glob: str, why: str) -> None:
    (tmp_path / "src").mkdir()
    (tmp_path / "src" / "a.py").write_text("def f() -> None: ...\n", encoding="utf-8")
    monkeypatch.chdir(tmp_path)
    with pytest.raises(ArchRuleError) as failed:
        functions(project()).that().reside_in(glob).should().have_type_hints().check()
    (found,) = failed.value.violations
    assert found.message == f'this rule examined zero units — reside_in("{glob}") matches no file: {why}', found.message
    functions(project()).that().reside_in("src/**").should().have_type_hints().check()
