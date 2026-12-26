"""`pypi_projects.py` against a stand-in for PyPI that does what PyPI's source does (plan 0686, task 68): one
exchange makes one project of those that have a pending publisher, in an order the caller does not choose, and
an account holds three pending publishers at a time. No network, no registry:

    python native/ci/test_pypi_projects.py
"""

import contextlib
import importlib.util
import io
import json
import pathlib
import tempfile
import unittest
import zipfile
from collections.abc import Mapping

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("pypi_projects", HERE / "pypi_projects.py")
assert spec is not None and spec.loader is not None
pypi_projects = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pypi_projects)

GITHUB = {"ACTIONS_ID_TOKEN_REQUEST_URL": "https://github.test/token?x=1", "ACTIONS_ID_TOKEN_REQUEST_TOKEN": "bearer-of-the-job"}
RELEASE = {"GITHUB_WORKFLOW_REF": "nielspeter/eess/.github/workflows/publish.yml@refs/tags/v1.1.0"}
REHEARSAL = {"GITHUB_WORKFLOW_REF": "nielspeter/eess/.github/workflows/publish-testpypi.yml@refs/heads/main"}
SEVEN = ["eess-binding", "eess", "eess-md", "eess-gherkin", "eess-mermaid", "eess-py", "eess-crossvalidate"]


class Registry:
    """PyPI's side: the projects it has, those with a pending publisher, and what was asked of it."""

    def __init__(self, has: list[str], pending: list[str], index: str = "https://pypi.org") -> None:
        self.has, self.pending, self.exchanges, self.identities, self.index = set(has), [], 0, 0, index
        self.add(*pending)

    def add(self, *names: str) -> None:
        """The owner adds pending publishers, as the form lets him: no more than three held at once."""
        assert len(self.pending) + len(names) <= pypi_projects.AT_ONCE, "PyPI's form refuses the fourth"
        self.pending += names

    def fetch(self, method: str, url: str, headers: Mapping[str, str], body: bytes | None) -> tuple[int, bytes]:
        if url == f"{self.index}/_/oidc/audience":
            return 200, b'{"audience": "pypi"}'
        if url == "https://github.test/token?x=1&audience=pypi":
            assert headers == {"Authorization": "bearer bearer-of-the-job"}
            self.identities += 1
            return 200, json.dumps({"value": f"identity-{self.identities}"}).encode()
        if url == f"{self.index}/_/oidc/mint-token":
            assert method == "POST" and body is not None and json.loads(body) == {"token": f"identity-{self.identities}"}
            self.exchanges += 1
            if self.pending:
                # The last first: never the order the wheels are in.
                self.has.add(self.pending.pop())
            if not self.has:
                return 422, json.dumps({"message": "Token request failed", "errors": [
                    {"code": "invalid-publisher", "description": "valid token, but no corresponding publisher"}]}).encode()
            return 200, json.dumps({"success": True, "token": "pypi-SECRET"}).encode()
        prefix = f"{self.index}/simple/"
        assert method == "GET" and url.startswith(prefix), url
        return (200 if url[len(prefix):].strip("/") in self.has else 404), b"{}"


def run(registry: Registry, names: list[str]) -> tuple[list[str] | None, str]:
    """What `make` answers (nothing where it stopped the run) and what it printed."""
    said = io.StringIO()
    with contextlib.redirect_stderr(said), contextlib.redirect_stdout(said):
        try:
            rehearsal = registry.index != "https://pypi.org"
            publisher = pypi_projects.publisher_of(REHEARSAL if rehearsal else RELEASE, "testpypi" if rehearsal else "release")
            made: list[str] | None = pypi_projects.make(names, GITHUB, registry.fetch, lambda seconds: None, publisher, index=registry.index)
        except SystemExit:
            made = None
    return made, said.getvalue()


class Projects(unittest.TestCase):
    def test_the_first_release_makes_seven_projects_in_three_rounds_of_three_publishers(self) -> None:
        # The owner adds the three the last message named; the job is run again.
        registry = Registry([], SEVEN[:3])
        made, said = run(registry, SEVEN)
        self.assertIsNone(made)
        self.assertEqual((registry.exchanges, sorted(registry.has)), (7, sorted(SEVEN[:3])))
        self.assertIn("https://pypi.org has no project eess-gherkin, eess-mermaid, eess-py, eess-crossvalidate after 7 exchange(s) "
                      "(made now: eess-binding, eess, eess-md)", said)
        self.assertIn("An account holds 3 pending publishers at once: add the next for eess-gherkin, eess-mermaid, eess-py at "
                      "https://pypi.org/manage/account/publishing/", said)
        self.assertIn('"Re-run failed jobs" (never "Re-run all jobs"', said)
        registry.add("eess-gherkin", "eess-mermaid", "eess-py")
        made, said = run(registry, SEVEN)
        self.assertIsNone(made)
        self.assertEqual((registry.exchanges, len(registry.has)), (7 + 4, 6))
        self.assertIn("has no project eess-crossvalidate after 4 exchange(s) (made now: eess-gherkin, eess-mermaid, eess-py)", said)
        self.assertIn("add the next for eess-crossvalidate at", said)
        registry.add("eess-crossvalidate")
        made, said = run(registry, SEVEN)
        self.assertEqual((made, registry.exchanges, sorted(registry.has)), (["eess-crossvalidate"], 7 + 4 + 1, sorted(SEVEN)))
        self.assertNotIn("SECRET", said)
        with self.assertRaises(AssertionError):
            Registry([], SEVEN)

    def test_three_new_projects_are_made_in_one_run(self) -> None:
        registry = Registry(SEVEN[:4], SEVEN[4:])
        made, said = run(registry, SEVEN)
        self.assertEqual((made, registry.exchanges, sorted(registry.has)), (SEVEN[4:], 3, sorted(SEVEN)))
        self.assertNotIn("SECRET", said)

    def test_another_index_is_asked_at_its_own_address(self) -> None:
        registry = Registry([], ["eess"], index="https://test.pypi.org")
        self.assertEqual((run(registry, ["eess"])[0], registry.exchanges), (["eess"], 1))
        made, said = run(Registry([], [], index="https://test.pypi.org"), ["eess"])
        self.assertIsNone(made)
        self.assertIn("https://test.pypi.org refused the exchange (invalid-publisher", said)
        self.assertIn("needs a pending publisher: owner nielspeter, repository eess, workflow publish-testpypi.yml, environment testpypi", said)

    def test_each_stop_names_the_publisher_this_jobs_identity_matches(self) -> None:
        # The rehearsal's is not the release's: a publisher added as the other's would never be found.
        made, said = run(Registry([], ["eess"], index="https://test.pypi.org"), ["eess", "eess-md"])
        self.assertIsNone(made)
        self.assertIn("add the next for eess-md at https://test.pypi.org/manage/account/publishing/ "
                      "(owner nielspeter, repository eess, workflow publish-testpypi.yml, environment testpypi)", said)
        self.assertNotIn("environment release", said)
        made, said = run(Registry([], ["eess"]), ["eess", "eess-md"])
        self.assertIn("at https://pypi.org/manage/account/publishing/ (owner nielspeter, repository eess, workflow publish.yml, environment release)", said)
        self.assertNotIn("testpypi", said)
        for variables, named in (({}, "release"), (RELEASE, ""), ({"GITHUB_WORKFLOW_REF": "nielspeter/eess"}, "release")):
            with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()) as refused:
                pypi_projects.publisher_of(variables, named)
            self.assertIn("which publisher this job is cannot be said", refused.getvalue())

    def test_a_later_release_exchanges_nothing(self) -> None:
        registry = Registry(SEVEN, [])
        self.assertEqual((run(registry, SEVEN)[0], registry.exchanges), ([], 0))

    def test_a_release_that_adds_one_project_makes_that_one(self) -> None:
        registry = Registry(SEVEN[:6], ["eess-crossvalidate"])
        self.assertEqual((run(registry, SEVEN)[0], registry.exchanges), (["eess-crossvalidate"], 1))

    def test_a_project_without_a_pending_publisher_stops_the_run_and_is_named(self) -> None:
        registry = Registry([name for name in SEVEN if name not in ("eess-md", "eess-py", "eess")], ["eess"])
        made, said = run(registry, SEVEN)
        self.assertIsNone(made)
        self.assertEqual(registry.exchanges, 3)
        self.assertIn("has no project eess-md, eess-py after 3 exchange(s) (made now: eess)", said)
        self.assertIn("workflow publish.yml, environment release", said)
        self.assertNotIn("SECRET", said)

    def test_no_publisher_at_all_is_pypis_refusal_in_its_words(self) -> None:
        registry = Registry([], [])
        made, said = run(registry, SEVEN)
        self.assertIsNone(made)
        self.assertEqual(registry.exchanges, 1)
        self.assertIn("invalid-publisher: valid token, but no corresponding publisher", said)

    def test_an_answer_that_is_neither_there_nor_not_there_is_no_answer(self) -> None:
        made, said = run(Registry([], []), [])
        self.assertEqual(made, [])

        def down(method: str, url: str, headers: Mapping[str, str], body: bytes | None) -> tuple[int, bytes]:
            return 503, b""

        with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()) as said_down:
            pypi_projects.exists("eess", down)
        self.assertIn("answered 503", said_down.getvalue())

    def test_an_answer_that_is_not_what_was_asked_for_is_a_sentence_and_no_traceback(self) -> None:
        def page(method: str, url: str, headers: Mapping[str, str], body: bytes | None) -> tuple[int, bytes]:
            return 200, b"<html>a proxy's page</html>"

        with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()) as said:
            pypi_projects.exchange(GITHUB, page)
        self.assertIn("answered without `audience`", said.getvalue())
        with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()) as said:
            pypi_projects.over_http("GET", "https://nowhere.invalid/token?secret=1", {}, None)
        self.assertIn("GET https://nowhere.invalid/token gave no answer", said.getvalue())
        self.assertNotIn("secret", said.getvalue())

    def test_a_job_without_an_identity_is_told_what_it_lacks(self) -> None:
        with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()) as said:
            pypi_projects.exchange({}, Registry([], SEVEN[:3]).fetch)
        self.assertIn("id-token: write", said.getvalue())

    def test_the_projects_are_the_names_the_wheels_say_in_the_folders_order(self) -> None:
        with tempfile.TemporaryDirectory() as made:
            first, second = pathlib.Path(made) / "1", pathlib.Path(made) / "2"
            for folder, wheels in ((first, {"eess_binding-1.0.4-py3-none-any.whl": "eess-binding", "eess_binding-1.0.4-cp312-abi3-x.whl": "eess-binding"}),
                                   (second, {"eess_py-1.0.0-py3-none-any.whl": "eess-py", "eess-1.0.4-py3-none-any.whl": "eess"})):
                folder.mkdir()
                for file, name in wheels.items():
                    with zipfile.ZipFile(folder / file, "w") as written:
                        written.writestr(f"{file.split('-')[0]}-{file.split('-')[1]}.dist-info/METADATA", f"Metadata-Version: 2.4\nName: {name}\n")
            self.assertEqual(pypi_projects.projects_of([first, second]), ["eess-binding", "eess", "eess-py"])
            (pathlib.Path(made) / "3").mkdir()
            with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()):
                pypi_projects.projects_of([pathlib.Path(made) / "3"])


if __name__ == "__main__":
    unittest.main()
