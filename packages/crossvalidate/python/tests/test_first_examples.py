"""The first example of each dialect's page on PyPI runs, is green over a project that keeps its rules, and finds what it says over
one that does not (bug 1289): the page is the `readme` of the package's own pyproject.toml. The pages on npm have the same in
`packages/crossvalidate/tests/the-first-example-of-each-readme-runs.test.ts`, and eess-py's in `packages/py/tests/test_docs.py`.
"""

import pathlib
import re
import subprocess
import sys
import tomllib

import pytest

PACKAGES = pathlib.Path(__file__).resolve().parents[3]
KEPT = {
    "docs/index.md": "# Shop\n\nSee [a story](story.md).\n",
    "docs/story.md": "# A story\n\nAs `checkout.feature` · 'Apply a code' has it.\n",
    "docs/architecture.mmd": "classDiagram\n  class OrderService {\n    <<service>>\n  }\n  class OrderRepository\n  OrderService --> OrderRepository\n",
    "specs/checkout.feature": "Feature: Checkout\n\n  Scenario: Apply a code\n    Given a code\n",
}
#: Each fault that an example is there to find: the page, the file that holds it, and what the run says of it.
FOUND = [
    ("md", "docs/index.md", "# Shop\n\nSee [a story](tale.md).\n", "docs/index.md:3"),
    ("md", "docs/untitled.md", "Text.\n", "docs/untitled.md:1"),
    ("gherkin", "specs/checkout.feature", KEPT["specs/checkout.feature"] * 2, "Apply a code"),
    ("mermaid", "docs/architecture.mmd", KEPT["docs/architecture.mmd"].replace("  OrderService --> OrderRepository\n", ""), "OrderService"),
    ("crossvalidate", "docs/story.md", "# A story\n\nAs `checkout.feature` · 'Apply two codes' has it.\n", "docs/story.md:3"),
]


def ran(package: str, folder: pathlib.Path, files: dict[str, str]) -> tuple[int, str]:
    """What a run of the page's first example over `files` ends with and says, as its command line there runs it."""
    page = tomllib.loads((PACKAGES / package / "python/pyproject.toml").read_text(encoding="utf-8"))["project"]["readme"]["text"]
    example, name = re.findall(r"^```python\n(# (\S+\.py)\n.*?)^```", page, re.M | re.S)[0]
    for file, text in {**files, name: example}.items():
        (folder / file).parent.mkdir(parents=True, exist_ok=True)
        (folder / file).write_text(text, encoding="utf-8")
    command = ["pytest", "-q", "-p", "no:cacheprovider", name] if name.startswith("test_") else ["eess", "check", name, "--format", "terminal"]
    assert " ".join(command[:1] if command[0] == "pytest" else command[:3]) in page and name in page.partition("```sh")[2]
    done = subprocess.run([sys.executable, "-m", *command], cwd=folder, capture_output=True, text=True, check=False)
    return done.returncode, done.stdout + done.stderr


@pytest.mark.parametrize("package", ["md", "gherkin", "mermaid", "crossvalidate"])
def test_the_first_example_is_green_over_a_project_that_keeps_its_rules(package: str, tmp_path: pathlib.Path) -> None:
    status, said = ran(package, tmp_path, KEPT)
    assert status == 0 and ("0 failing" in said or "1 passed" in said), said


@pytest.mark.parametrize(("package", "file", "fault", "finding"), FOUND)
def test_the_first_example_finds_what_its_page_says(package: str, file: str, fault: str, finding: str, tmp_path: pathlib.Path) -> None:
    status, said = ran(package, tmp_path, {**KEPT, file: fault})
    assert status == 1 and finding in said, said
