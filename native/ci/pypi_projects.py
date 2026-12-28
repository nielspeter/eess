"""Before a release's wheels are uploaded (plan 0686, task 68; bug 1065): every project they belong to exists
on PyPI, so that no upload is refused halfway through a release and nothing is uploaded until all can be.

    python native/ci/pypi_projects.py --environment <the job's> [--index https://test.pypi.org] <folder of wheels>...

Why it is needed, read in PyPI's own source on 2026-12-25 (`warehouse/oidc/views.py`, `mint_token_from_oidc`,
and `PendingGitHubPublisher.reify` in `warehouse/oidc/models/github.py`): a project that does not exist yet
is made from its *pending* trusted publisher when the workflow exchanges its identity for an upload token, and
one exchange makes one project. The token it answers with is for the projects the publisher has by then. eess's
seven projects share one publisher (`publish.yml`, the environment `release`), so an upload begun after the
first exchange would be refused for six of them.

**PyPI holds one pending publisher for one configuration** (owner, repository, workflow, environment), and all
seven projects have the same one: the form refuses a second with "A pending trusted publisher matching this
configuration has already been registered for a different project name" (met on test.pypi.org, 2026-12-27).
So a first release makes its projects one in each run of the job, in seven rounds: a publisher added, the job
run, the next added, the job run again. (An account may hold three pending publishers, as
`warehouse/accounts/views.py` says, but of three configurations: that limit is never reached here.)

So this asks PyPI which of the wheels' projects it does not have. Where one is missing it exchanges the
workflow's identity once (the token is dropped, never printed, and ends by itself after fifteen minutes), which
makes the project that has the pending publisher, and asks again. Where a project is still missing, the run
stops, before anything is uploaded, and names the one project to add a pending publisher for. Each round but
the last stops so, by design. From the second release on every project exists, and nothing is exchanged here.
Running it again is always safe.

**The question is the simple page, and its "no" is a minute old.** A project with no file has a simple page
(200, an empty list of files: test.pypi.org's `eess`, 2026-12-28). But the index's cache keeps a 404 for 60
seconds (measured there the same day: a name nobody has was fetched anew at 0, 60, 121 and 181 seconds; a query
string and `Cache-Control: no-cache` change nothing), and making a project does not take that answer back. The
first rehearsal asked, exchanged, and asked again for 57 seconds: every answer was the first one, and it said
of a project it had just made that it was not there. So after an exchange this asks every `EVERY` seconds for
`PATIENCE` seconds, three times what the cache keeps, and stops asking when one project has appeared, which is
all that one exchange can make.

"PyPI has the project" is not "this job may upload to it" either: a publisher added with no environment is
another publisher ("(Any)"), its project is made and found here, and the upload's token, made from the publisher
that names the environment, is refused for it (bug 1066). Nothing asked here without the owner's login shows which
publisher a project has, so each stop says to fill the environment in, and RELEASING.md says how to look.

"PyPI has the project" is not "the project is eess's": a name someone else took answers the same. Before the
round that uploads is approved, all of them are under "Your projects" on pypi.org (RELEASING.md).

`--index` names another index that does as PyPI does, which is TestPyPI (`publish-testpypi.yml`).
`--environment` is the environment the job runs in, which no variable of GitHub's carries: with the
workflow's file, read from `GITHUB_WORKFLOW_REF`, it is the publisher this job's identity matches, and so the
one each stop tells its reader to add.

Uses GitHub's `ACTIONS_ID_TOKEN_REQUEST_URL` and `ACTIONS_ID_TOKEN_REQUEST_TOKEN` (a job with `id-token:
write`), as PyPI documents the exchange (docs.pypi.org, "Using a publisher", the manual way). Standard
library only."""

from __future__ import annotations

import json
import os
import pathlib
import re
import sys
import time
import urllib.error
import urllib.request
import zipfile
from collections.abc import Callable, Mapping
from typing import NoReturn

PYPI = "https://pypi.org"
#: After an exchange: how often the index is asked again, and for how long (its cache keeps a 404 for 60 seconds).
EVERY, PATIENCE = 10, 180


def publisher_of(environment: Mapping[str, str], named: str) -> str:
    """The pending publisher that the identity of this job matches, for the one who adds it: the workflow's own
    file, from `GITHUB_WORKFLOW_REF` (`owner/repository/.github/workflows/<file>@<ref>`), and the job's environment."""
    ref = environment.get("GITHUB_WORKFLOW_REF", "")
    found = re.fullmatch(r"([^/]+)/([^/]+)/\.github/workflows/([^/@]+)@.+", ref)
    if found is None or not named:
        die(f"which publisher this job is cannot be said: GITHUB_WORKFLOW_REF is {ref!r} and --environment {named!r}")
    return (f"owner {found[1]}, repository {found[2]}, workflow {found[3]}, environment {named}: the form lets the environment "
            "be empty, and an upload is refused for a project added so")

#: `fetch(method, url, headers, body)` answers the status and the body.
Fetch = Callable[[str, str, Mapping[str, str], bytes | None], tuple[int, bytes]]


def die(message: str) -> NoReturn:
    print(f"pypi-projects: {message}", file=sys.stderr)
    raise SystemExit(1)


def over_http(method: str, url: str, headers: Mapping[str, str], body: bytes | None) -> tuple[int, bytes]:
    request = urllib.request.Request(url, data=body, method=method, headers=dict(headers))
    try:
        with urllib.request.urlopen(request, timeout=30) as answer:
            return answer.status, answer.read()
    except urllib.error.HTTPError as refused:
        return refused.code, refused.read()
    except OSError as failed:
        # No answer at all (a timeout, no route): the address without its query, which may hold a token's request.
        die(f"{method} {url.partition('?')[0]} gave no answer ({type(failed).__name__}): nothing was uploaded, run the job again")


def read(body: bytes, key: str, of: str) -> str:
    """`key` of a JSON answer; an answer that is not that is said in a sentence, without its body."""
    try:
        value = json.loads(body)[key]
    except (ValueError, KeyError, TypeError):
        die(f"{of} answered without `{key}`: nothing was uploaded, run the job again")
    return str(value)


def projects_of(folders: list[pathlib.Path]) -> list[str]:
    """The name each wheel in `folders` says in its metadata, once, in the folders' order."""
    names: list[str] = []
    for folder in folders:
        wheels = sorted(folder.glob("*.whl"))
        if not wheels:
            die(f"no wheel in {folder}")
        for wheel in wheels:
            with zipfile.ZipFile(wheel) as opened:
                metadata = [n for n in opened.namelist() if n.endswith(".dist-info/METADATA")]
                if len(metadata) != 1:
                    die(f"{wheel.name} holds {len(metadata)} METADATA files, not one")
                said = [line[6:] for line in opened.read(metadata[0]).decode("utf-8").splitlines() if line.startswith("Name: ")]
            if len(said) < 1:
                die(f"{wheel.name} names no project")
            if said[0] not in names:
                names.append(said[0])
    return names


def exists(name: str, fetch: Fetch, index: str = PYPI) -> bool:
    """Whether the index has the project; any answer but 200 and 404 is no answer."""
    status, _ = fetch("GET", f"{index}/simple/{name}/", {"Accept": "application/vnd.pypi.simple.v1+json"}, None)
    if status not in (200, 404):
        die(f"{index}/simple/{name}/ answered {status}: whether the project exists is not known")
    return status == 200


def to_do(name: str, index: str, publisher: str) -> str:
    """The one thing its reader does after a stop: a pending publisher for one project, and the same job again."""
    return (f"Nothing was uploaded. PyPI holds one pending publisher for one configuration, so a release's new projects are made "
            f"one in each run: add a pending publisher for {name} at {index}/manage/account/publishing/ (PyPI project name "
            f"{name}, {publisher}), then \"Re-run failed jobs\" (never \"Re-run all jobs\", which builds other wheels).")


def exchange(environment: Mapping[str, str], fetch: Fetch, index: str = PYPI, otherwise: str = "Nothing was uploaded.") -> None:
    """The workflow's identity, exchanged at PyPI for an upload token, which is dropped."""
    url, bearer = environment.get("ACTIONS_ID_TOKEN_REQUEST_URL"), environment.get("ACTIONS_ID_TOKEN_REQUEST_TOKEN")
    if not url or not bearer:
        die("no ACTIONS_ID_TOKEN_REQUEST_URL: the job needs `permissions: id-token: write`")
    status, body = fetch("GET", f"{index}/_/oidc/audience", {}, None)
    if status != 200:
        die(f"{index}/_/oidc/audience answered {status}")
    audience = read(body, "audience", f"{index}/_/oidc/audience")
    status, body = fetch("GET", f"{url}&audience={audience}", {"Authorization": f"bearer {bearer}"}, None)
    if status != 200:
        die(f"GitHub gave no identity token ({status})")
    identity = read(body, "value", "GitHub's identity token request")
    sent = json.dumps({"token": identity}).encode("utf-8")
    status, body = fetch("POST", f"{index}/_/oidc/mint-token", {"Content-Type": "application/json"}, sent)
    if status != 200:
        # PyPI's refusal names no secret: its `errors` say why (no publisher, a name taken since).
        try:
            errors = json.loads(body).get("errors", [])
            why = "; ".join(f"{e.get('code')}: {e.get('description')}" for e in errors)
        except (ValueError, AttributeError, TypeError):
            why = ""
        die(f"{index} refused the exchange ({why or f'status {status}'}), as it does where no project has this job's publisher "
            f"and none is pending. {otherwise}")


def make(names: list[str], environment: Mapping[str, str], fetch: Fetch, wait: Callable[[float], None], publisher: str,
         index: str = PYPI) -> list[str]:
    """Each of `names` the index did not have and has after one exchange, which is one at most; stops where one is
    still not there, naming the first of them as the one to add a pending publisher for."""
    missing = [name for name in names if not exists(name, fetch, index)]
    if not missing:
        return []
    exchange(environment, fetch, index, to_do(missing[0], index, publisher))
    still, waited = missing, 0
    while True:
        still = [name for name in still if not exists(name, fetch, index)]
        # One exchange makes one project: once one has appeared, no other will.
        if len(still) < len(missing) or waited >= PATIENCE:
            break
        if not waited:
            print(f"pypi-projects: one exchange made; asking {index} for up to {PATIENCE} seconds which project it made, for its "
                  "cache keeps the answer \"not there\" for a minute", flush=True)
        wait(EVERY)
        waited += EVERY
    made = [name for name in missing if name not in still]
    if not still:
        return made
    die(f"{index} has no project {', '.join(still)}" + (f" (made now: {', '.join(made)})" if made else "") + ". "
        + to_do(still[0], index, publisher))


def main() -> None:
    args, index, named = sys.argv[1:], PYPI, ""
    while len(args) > 1 and args[0] in ("--index", "--environment"):
        if args[0] == "--index":
            index = args[1].rstrip("/")
        else:
            named = args[1]
        args = args[2:]
    folders = [pathlib.Path(arg) for arg in args]
    if not folders or not named or not index.startswith("https://") or any(arg.startswith("-") for arg in args):
        die("usage: pypi_projects.py --environment <the job's> [--index https://test.pypi.org] <folder of wheels>...")
    names = projects_of(folders)
    made = make(names, os.environ, over_http, time.sleep, publisher_of(os.environ, named), index=index)
    print(f"pypi-projects: {index} has the {len(names)} projects of these wheels ({', '.join(names)}); "
          + (f"made now from its pending publisher: {', '.join(made)}" if made else "none was made now")
          + ". Before the upload is let go: each is under \"Your projects\" there, for a name another took answers the same")


if __name__ == "__main__":
    main()
