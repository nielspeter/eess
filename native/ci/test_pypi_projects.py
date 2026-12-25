"""`pypi_projects.py` against a stand-in for PyPI that does what PyPI's source does (plan 0686, task 68): one
exchange makes one project of those that have a pending publisher, in an order the caller does not choose. No
network, no registry:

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
SEVEN = ["eess-binding", "eess", "eess-md", "eess-gherkin", "eess-mermaid", "eess-py", "eess-crossvalidate"]


class Registry:
    """PyPI's side: the projects it has, those with a pending publisher, and what was asked of it."""

    def __init__(self, has: list[str], pending: list[str]) -> None:
        self.has, self.pending, self.exchanges, self.identities = set(has), list(pending), 0, 0

    def fetch(self, method: str, url: str, headers: Mapping[str, str], body: bytes | None) -> tuple[int, bytes]:
        if url == "https://pypi.org/_/oidc/audience":
            return 200, b'{"audience": "pypi"}'
        if url == "https://github.test/token?x=1&audience=pypi":
            assert headers == {"Authorization": "bearer bearer-of-the-job"}
            self.identities += 1
            return 200, json.dumps({"value": f"identity-{self.identities}"}).encode()
        if url == "https://pypi.org/_/oidc/mint-token":
            assert method == "POST" and body is not None and json.loads(body) == {"token": f"identity-{self.identities}"}
            self.exchanges += 1
            if self.pending:
                # The last first: never the order the wheels are in.
                self.has.add(self.pending.pop())
            if not self.has:
                return 422, json.dumps({"message": "Token request failed", "errors": [
                    {"code": "invalid-publisher", "description": "valid token, but no corresponding publisher"}]}).encode()
            return 200, json.dumps({"success": True, "token": "pypi-SECRET"}).encode()
        prefix = "https://pypi.org/simple/"
        assert method == "GET" and url.startswith(prefix), url
        return (200 if url[len(prefix):].strip("/") in self.has else 404), b"{}"


def run(registry: Registry, names: list[str]) -> tuple[list[str] | None, str]:
    """What `make` answers (nothing where it stopped the run) and what it printed."""
    said = io.StringIO()
    with contextlib.redirect_stderr(said), contextlib.redirect_stdout(said):
        try:
            made: list[str] | None = pypi_projects.make(names, GITHUB, registry.fetch, lambda seconds: None)
        except SystemExit:
            made = None
    return made, said.getvalue()


class Projects(unittest.TestCase):
    def test_the_first_release_exchanges_once_for_each_project_and_every_one_is_there(self) -> None:
        registry = Registry([], SEVEN)
        made, said = run(registry, SEVEN)
        self.assertEqual((made, registry.exchanges, sorted(registry.has)), (SEVEN, 7, sorted(SEVEN)))
        self.assertNotIn("SECRET", said)

    def test_a_later_release_exchanges_nothing(self) -> None:
        registry = Registry(SEVEN, [])
        self.assertEqual((run(registry, SEVEN)[0], registry.exchanges), ([], 0))

    def test_a_release_that_adds_one_project_makes_that_one(self) -> None:
        registry = Registry(SEVEN[:6], ["eess-crossvalidate"])
        self.assertEqual((run(registry, SEVEN)[0], registry.exchanges), (["eess-crossvalidate"], 1))

    def test_a_project_without_a_pending_publisher_stops_the_run_and_is_named(self) -> None:
        registry = Registry([], [name for name in SEVEN if name not in ("eess-md", "eess-py")])
        made, said = run(registry, SEVEN)
        self.assertIsNone(made)
        self.assertEqual(registry.exchanges, 7)
        self.assertIn("PyPI has no project eess-md, eess-py after 7 exchange(s)", said)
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

    def test_a_job_without_an_identity_is_told_what_it_lacks(self) -> None:
        with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()) as said:
            pypi_projects.exchange({}, Registry([], SEVEN).fetch)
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
