"""`pypi_projects.py` against a stand-in for PyPI that does what PyPI does (plan 0686, task 68; bug 1065): one
exchange makes one project, the one that has the pending publisher; the form holds one pending publisher for one
configuration, and all of eess's projects share one; and the simple page that answered 404 answers 404 from the
index's cache for a minute more, whatever was made in between. No network, no registry:

    python native/ci/test_pypi_projects.py
"""

import contextlib
import importlib.util
import io
import json
import pathlib
import re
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
#: In the order of the wheels' file names, which is the order the job names them in.
SEVEN = ["eess", "eess-binding", "eess-crossvalidate", "eess-gherkin", "eess-md", "eess-mermaid", "eess-py"]

#: What a run prints before it asks again, and all it prints where the last project is made.
WAITING = ("pypi-projects: one exchange made; asking https://pypi.org for up to 180 seconds which project it made, for its cache "
           'keeps the answer "not there" for a minute\n')


class Registry:
    """PyPI's side: the projects it has, the one pending publisher, its cache's old answers, a clock, and what was
    asked of it."""

    #: How long the index's cache answers 404 after it first did (measured on test.pypi.org, 2026-12-28).
    CACHED = 60

    def __init__(self, has: list[str], pending: str | None = None, index: str = "https://pypi.org") -> None:
        self.has, self.pending, self.exchanges, self.identities, self.index = set(has), pending, 0, 0, index
        self.now, self.not_found_until = 0.0, dict[str, float]()

    def add(self, name: str) -> None:
        """The owner adds a pending publisher, as the form lets him: one for one configuration."""
        assert self.pending is None, "A pending trusted publisher matching this configuration has already been registered for a different project name."
        self.pending = name

    def wait(self, seconds: float) -> None:
        self.now += seconds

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
            self.now += 1
            if self.pending is not None:
                self.has.add(self.pending)
                self.pending = None
            if not self.has:
                return 422, json.dumps({"message": "Token request failed", "errors": [
                    {"code": "invalid-publisher", "description": "valid token, but no corresponding publisher"}]}).encode()
            return 200, json.dumps({"success": True, "token": "pypi-SECRET"}).encode()
        prefix = f"{self.index}/simple/"
        assert method == "GET" and url.startswith(prefix), url
        name = url[len(prefix):].strip("/")
        if self.now < self.not_found_until.get(name, 0):
            return 404, b"404 Not Found"
        if name in self.has:
            # A project with no file yet: the page is there, and lists nothing.
            return 200, json.dumps({"name": name, "files": [], "versions": []}).encode()
        self.not_found_until[name] = self.now + self.CACHED
        return 404, b"404 Not Found"


def run(registry: Registry, names: list[str]) -> tuple[list[str] | None, str]:
    """What `make` answers (nothing where it stopped the run) and what it printed."""
    said = io.StringIO()
    with contextlib.redirect_stderr(said), contextlib.redirect_stdout(said):
        try:
            rehearsal = registry.index != "https://pypi.org"
            publisher = pypi_projects.publisher_of(REHEARSAL if rehearsal else RELEASE, "testpypi" if rehearsal else "release")
            made: list[str] | None = pypi_projects.make(names, GITHUB, registry.fetch, registry.wait, publisher, index=registry.index)
        except SystemExit:
            made = None
    return made, said.getvalue()


def round_of(registry: Registry, add: str | None) -> tuple[list[str] | None, str, str | None]:
    """One run of the job after the owner added a pending publisher for `add`: what `make` answered, what it
    printed, and the one project its stop says to add next."""
    if add is not None:
        registry.add(add)
    made, said = run(registry, SEVEN)
    named = re.findall(r"add a pending publisher for (\S+) at ", said)
    assert len(named) <= 1, said
    return made, said, named[0] if named else None


class Projects(unittest.TestCase):
    def test_the_first_release_makes_seven_projects_in_seven_rounds_of_one_publisher(self) -> None:
        # Before any publisher: the index refuses the exchange, and the stop names the first project to add.
        registry = Registry([])
        made, said, add = round_of(registry, None)
        self.assertEqual((made, registry.exchanges, add), (None, 1, SEVEN[0]))
        self.assertIn("invalid-publisher: valid token, but no corresponding publisher", said)
        for number in range(1, 8):
            with self.subTest(round=number):
                assert add is not None
                adding, before = add, registry.exchanges
                made, said, add = round_of(registry, adding)
                # One exchange in each round, which makes the one project that had the publisher.
                self.assertEqual((registry.exchanges - before, sorted(registry.has)), (1, sorted(SEVEN[:number])))
                self.assertNotIn("SECRET", said)
                if number < 7:
                    self.assertIsNone(made)
                    self.assertEqual(add, SEVEN[number])
                    self.assertIn(f"https://pypi.org has no project {', '.join(SEVEN[number:])} (made now: {adding}). Nothing was uploaded.", said)
                    self.assertIn(f"add a pending publisher for {add} at https://pypi.org/manage/account/publishing/ (PyPI project name "
                                  f"{add}, owner nielspeter, repository eess, workflow publish.yml, environment release: the form lets the environment be empty, and an upload is refused for a project added so), then "
                                  '"Re-run failed jobs" (never "Re-run all jobs"', said)
                    self.assertIn("one pending publisher for one configuration", said)
                else:
                    self.assertEqual((made, add, said), ([SEVEN[6]], None, WAITING))
        self.assertEqual(registry.exchanges, 8)
        # The form's own refusal, which the first rehearsal met: a second publisher while one is pending.
        registry = Registry([], SEVEN[0])
        with self.assertRaises(AssertionError):
            registry.add(SEVEN[1])

    def test_a_later_release_exchanges_nothing(self) -> None:
        registry = Registry(SEVEN)
        self.assertEqual((run(registry, SEVEN), registry.exchanges, registry.now), (([], ""), 0, 0))

    def test_a_project_made_now_is_seen_once_the_cache_forgets_that_it_was_not_there(self) -> None:
        # What the first rehearsal met: the page asked before the exchange answers 404 for a minute after it.
        registry = Registry(SEVEN[:6], SEVEN[6])
        made, said = run(registry, SEVEN)
        self.assertEqual((made, registry.exchanges, said), ([SEVEN[6]], 1, WAITING))
        self.assertGreaterEqual(registry.now, Registry.CACHED)
        self.assertLess(registry.now, Registry.CACHED + 2 * pypi_projects.EVERY)

    def test_a_run_with_no_publisher_added_waits_the_cache_out_and_names_the_same_project_again(self) -> None:
        # The state the first rehearsal left: `eess` is there, empty; nothing is pending.
        registry = Registry(["eess"], index="https://test.pypi.org")
        made, said = run(registry, SEVEN)
        self.assertEqual((made, registry.exchanges), (None, 1))
        self.assertGreaterEqual(registry.now, 2 * Registry.CACHED)
        self.assertIn("https://test.pypi.org has no project eess-binding, eess-crossvalidate, eess-gherkin, eess-md, eess-mermaid, eess-py. "
                      "Nothing was uploaded.", said)
        self.assertNotIn("made now", said)
        self.assertIn("add a pending publisher for eess-binding at https://test.pypi.org/manage/account/publishing/ (PyPI project name "
                      "eess-binding, owner nielspeter, repository eess, workflow publish-testpypi.yml, environment testpypi: the form lets the environment be empty, and an upload is refused for a project added so)", said)

    def test_another_index_is_asked_at_its_own_address(self) -> None:
        registry = Registry([], "eess", index="https://test.pypi.org")
        self.assertEqual((run(registry, ["eess"])[0], registry.exchanges), (["eess"], 1))
        made, said = run(Registry([], index="https://test.pypi.org"), ["eess"])
        self.assertIsNone(made)
        self.assertIn("https://test.pypi.org refused the exchange (invalid-publisher", said)
        self.assertIn("add a pending publisher for eess at https://test.pypi.org/manage/account/publishing/ (PyPI project name eess, "
                      "owner nielspeter, repository eess, workflow publish-testpypi.yml, environment testpypi: the form lets the environment be empty, and an upload is refused for a project added so)", said)

    def test_each_stop_names_the_publisher_this_jobs_identity_matches(self) -> None:
        # The rehearsal's is not the release's: a publisher added as the other's would never be found.
        made, said = run(Registry([], "eess", index="https://test.pypi.org"), ["eess", "eess-md"])
        self.assertIsNone(made)
        self.assertIn("add a pending publisher for eess-md at https://test.pypi.org/manage/account/publishing/ "
                      "(PyPI project name eess-md, owner nielspeter, repository eess, workflow publish-testpypi.yml, environment testpypi: the form lets the environment be empty, and an upload is refused for a project added so)", said)
        self.assertNotIn("environment release", said)
        made, said = run(Registry([], "eess"), ["eess", "eess-md"])
        self.assertIn("at https://pypi.org/manage/account/publishing/ (PyPI project name eess-md, owner nielspeter, repository eess, "
                      "workflow publish.yml, environment release: the form lets the environment be empty, and an upload is refused for a project added so)", said)
        self.assertNotIn("testpypi", said)
        for variables, named in (({}, "release"), (RELEASE, ""), ({"GITHUB_WORKFLOW_REF": "nielspeter/eess"}, "release")):
            with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()) as refused:
                pypi_projects.publisher_of(variables, named)
            self.assertIn("which publisher this job is cannot be said", refused.getvalue())

    def test_a_release_that_adds_one_project_makes_that_one(self) -> None:
        registry = Registry(SEVEN[:6], "eess-py")
        self.assertEqual((run(registry, SEVEN)[0], registry.exchanges), (["eess-py"], 1))

    def test_a_publisher_added_for_another_project_than_the_one_named_is_made_and_said(self) -> None:
        registry = Registry(["eess-binding", "eess-gherkin", "eess-mermaid", "eess-crossvalidate"], "eess-py")
        made, said = run(registry, SEVEN)
        self.assertEqual((made, registry.exchanges), (None, 1))
        self.assertIn("has no project eess, eess-md (made now: eess-py). Nothing was uploaded.", said)
        self.assertIn("add a pending publisher for eess at ", said)
        self.assertNotIn("SECRET", said)

    def test_an_answer_that_is_neither_there_nor_not_there_is_no_answer(self) -> None:
        made, said = run(Registry([]), [])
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
            pypi_projects.exchange({}, Registry([], "eess").fetch)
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
