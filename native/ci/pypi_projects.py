"""Before a release's wheels are uploaded (plan 0686, task 68): every project they belong to exists on
PyPI, so that no upload is refused halfway through a release.

    python native/ci/pypi_projects.py --environment <the job's> [--index https://test.pypi.org] <folder of wheels>...

Why it is needed, read in PyPI's own source on 2026-12-25 (`warehouse/oidc/views.py`, `mint_token_from_oidc`,
and `PendingGitHubPublisher.reify` in `warehouse/oidc/models/github.py`): a project that does not exist yet
is made from its *pending* trusted publisher when the workflow exchanges its identity for an upload token, and
one exchange makes one project, whichever of the matching pending publishers PyPI finds first. The token it
answers with is for the projects the publisher has by then. eess's seven projects share one publisher
(`publish.yml`, the environment `release`), so the first release needs seven exchanges before any token is
for all seven; an upload begun after the first would be refused for six of them.

So this asks PyPI which of the wheels' projects it does not have, exchanges the workflow's identity once for
each (the token is dropped, never printed, and ends by itself after fifteen minutes), and asks again. A
project PyPI still does not have then has no pending publisher: the run stops, before anything is uploaded,
and says what to add on pypi.org. From the second release on every project exists, and nothing is exchanged
here. Running it again is always safe.

**An account holds three pending publishers at a time** (`warehouse/accounts/views.py`, read the same day:
"You can't register more than 3 pending trusted publishers at once"), so seven projects are made in three
rounds: three publishers added, the job run, three more, the job run again, the last, and again. Each
round but the last stops here, by design, and names the projects to add next.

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
#: How many pending publishers PyPI lets one account hold at a time.
AT_ONCE = 3


def publisher_of(environment: Mapping[str, str], named: str) -> str:
    """The pending publisher that the identity of this job matches, for the one who adds it: the workflow's own
    file, from `GITHUB_WORKFLOW_REF` (`owner/repository/.github/workflows/<file>@<ref>`), and the job's environment."""
    ref = environment.get("GITHUB_WORKFLOW_REF", "")
    found = re.fullmatch(r"([^/]+)/([^/]+)/\.github/workflows/([^/@]+)@.+", ref)
    if found is None or not named:
        die(f"which publisher this job is cannot be said: GITHUB_WORKFLOW_REF is {ref!r} and --environment {named!r}")
    return f"owner {found[1]}, repository {found[2]}, workflow {found[3]}, environment {named}"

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


def exchange(environment: Mapping[str, str], fetch: Fetch, index: str = PYPI, publisher: str = "this workflow's, in this job's environment") -> None:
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
        die(f"{index} refused the exchange ({why or f'status {status}'}). A project that is not there yet needs a pending "
            f"publisher: {publisher}")


def make(names: list[str], environment: Mapping[str, str], fetch: Fetch, wait: Callable[[float], None], publisher: str,
         tries: int = 6, index: str = PYPI) -> list[str]:
    """Each of `names` the index did not have, after an exchange for each has made it; stops where one is still
    not there, naming the ones to add a pending publisher for next."""
    missing = [name for name in names if not exists(name, fetch, index)]
    for _ in missing:
        exchange(environment, fetch, index, publisher)
    still = missing
    for attempt in range(tries):
        still = [name for name in still if not exists(name, fetch, index)]
        if not still:
            return missing
        if attempt + 1 < tries:
            wait(10)
    made = [name for name in missing if name not in still]
    die(
        f"{index} has no project {', '.join(still)} after {len(missing)} exchange(s)"
        + (f" (made now: {', '.join(made)})" if made else "")
        + f", so none of them has a pending publisher. Nothing was uploaded. An account holds {AT_ONCE} pending publishers at "
        f"once: add the next for {', '.join(still[:AT_ONCE])} at {index}/manage/account/publishing/ ({publisher}), then "
        "\"Re-run failed jobs\" (never \"Re-run all jobs\", which builds other wheels). If they were added, the answer "
        "may be an old one: re-run the same way."
    )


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
          + (f"made now from their pending publishers: {', '.join(made)}" if made else "none was made now")
          + ". Before the upload is let go: each is under \"Your projects\" there, for a name another took answers the same")


if __name__ == "__main__":
    main()
