# Bug 1065: the first PyPI release counted on three pending publishers at once and on an answer a minute old

## Status

- **State:** Fixed — 2026-12-28, on the branch `fix-pypi-first-release-rounds`: `native/ci/pypi_projects.py` makes one project in each run of the job, asks the index again for three minutes after its exchange, and names one project at each stop. Proven against the stand-in, and against TestPyPI by the rehearsal of 2026-12-28 (run 52202388421).
- **Severity:** Medium: no false pass and nothing uploaded. The first release's Python half could not get past its first step as it was written and documented: the owner's instruction (three pending publishers) is refused by PyPI's form, and the job said of a project it had just made that it was not there. Found before the release, by the rehearsal that exists for it.
- **Origin:** rehearsal · run 52176485816 of `publish-testpypi.yml` on `main`, job `publish-testpypi`, 2026-12-27 ([plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), task 68)
- **Reported:** 2026-12-27 · **Fixed:** 2026-12-28

## Symptom

Two things, both at the step "Every project of the release exists on TestPyPI".

1. **The form refuses the second pending publisher.** `RELEASING.md` and the job's own message said to add three pending
   publishers at a time. The owner added one for `eess` (repository `eess`, workflow `publish-testpypi.yml`, environment
   `testpypi`), and the form refused the next name: "A pending trusted publisher matching this configuration has already
   been registered for a different project name. Please contact PyPI's admins if this wasn't intentional."
2. **The job did not see the project it had made.** It made seven exchanges, all accepted, and stopped 57 seconds after
   its first question:

   ```
   pypi-projects: https://test.pypi.org has no project eess, eess-binding, eess-crossvalidate, eess-gherkin, eess-md,
   eess-mermaid, eess-py after 7 exchange(s), so none of them has a pending publisher. Nothing was uploaded. An account
   holds 3 pending publishers at once: add the next for eess, eess-binding, eess-crossvalidate at …
   ```

   `eess` was by then under the owner's "Your projects" on test.pypi.org, made by the first exchange from its pending
   publisher. The message named it as the first to add a publisher for.

## Root cause

1. **The limit that binds is one for a configuration, not three for an account.** The three was read in warehouse's
   source (`warehouse/accounts/views.py`) and is real, but it counts an account's pending publishers of any
   configuration. A pending publisher is also unique by its configuration (owner, repository, workflow, environment),
   whatever project it names, and eess's seven projects share one configuration for each index. So one can be pending at
   a time, and the stand-in (`native/ci/test_pypi_projects.py`) modelled the account's limit only.
2. **The index's cache keeps a 404 for a minute, and the job asked for 50 seconds.** The first reading of the run was
   that a project with no file answers 404 on its simple page. It does not. Asked on 2026-12-28, without a login:

   | asked of test.pypi.org                                   | `eess` (made, no file)                  | a name nobody has |
   | -------------------------------------------------------- | --------------------------------------- | ----------------- |
   | `/simple/<name>/`, `application/vnd.pypi.simple.v1+json` | 200, `"files":[]`, `"versions":[]`      | 404               |
   | `/simple/<name>/`, `text/html`                           | 200, a page with no link                | 404               |
   | `/pypi/<name>/json`                                      | 404                                     | 404               |
   | `/project/<name>/`                                       | 200, a "Client Challenge" page for both | the same page     |
   | `/rss/project/<name>/releases.xml`                       | 200, a feed with no item                | 404               |
   | XML-RPC `package_roles` (a POST to `/pypi`)              | one role, `Owner`                       | no role           |

   What answered 404 in the run was the cache in front of the index. A name nobody has, fetched every 15 seconds, was
   fetched anew (`x-cache: MISS, MISS`) at 0, 60, 121 and 181 seconds and came from the cache in between: a 404 is kept
   for 60 seconds. A query string does not make another entry (`?x` after the bare address was a `HIT`), and
   `Cache-Control: no-cache` on the request changes nothing. `make()` asked each name before its exchanges, which put
   the 404 in the cache, and then again six times, 10 seconds apart: its last question came 57 seconds after its first,
   three seconds before the cache would have asked the index again. Making a project takes no cached 404 back.

   The stand-in answered the truth at once, so no test could see it.

## Fix

The design is kept: **nothing is uploaded until every project of the release exists**, asked of the simple page, which
does see a project with no file. What changes is how the projects are made and how long the question is asked.

- `make()` exchanges **once** where a project is missing (one pending publisher can exist, so one project can be made),
  then asks the index every 10 seconds for up to 180 seconds, three times what the cache keeps, and stops asking when
  one project has appeared. Where one is still missing it stops the job, before any upload, and names **one** project:
  the first still missing, with the form's five values (PyPI project name, owner, repository, workflow, environment), then
  "Re-run failed jobs". A first release is seven such rounds; from the second on every project exists, nothing is
  exchanged and nothing is waited for.
- Where the index refuses the exchange (no project has the publisher yet and none is pending), the stop names the first
  project in the same words.
- `AT_ONCE = 3` is gone. `RELEASING.md` ("One-time setup on pypi.org"), the two workflows' comments and the open box of
  [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) say one at a time, and why the
  account's three is not the limit met.
- The stand-in learns both facts: `add()` refuses a second pending publisher, as the form does, and a simple page that
  answered 404 answers 404 for 60 seconds of the stand-in's clock, which `make()`'s waiting moves.

**Considered and not built: uploading project by project, in the order of their dependencies**, stopping where the index
refuses a project. It needs no question about what exists, but it leaves a release half on PyPI between the owner's
rounds, and the upload is `pypa/gh-action-pypi-publish`, whose authors do not support calling it more than once in a job
(its README at the pinned commit: "invoking `pypi-publish` more than once in the same job is not considered supported"):
it would be seven jobs, or the action replaced by our own upload and attestation code. The question can be asked, so the
stronger promise is kept. **XML-RPC `package_roles`** answers at once (a POST is not cached) and says whose the project
is, but it is the index's oldest interface, most of it switched off (`package_releases` answers "PyPI no longer supports
the XMLRPC package_releases method"); the simple page is the standard one, and a minute's wait in seven runs is its whole
cost.

**Rode along, and is no part of this bug:** `native/crates/eess-py-native/tests/sabotage.py` declares no base to hold
no rows any more (`HOLDS_NONE` is empty). eess-py merged into `main` on 2026-12-27, so `--check` said on every pull
request into `main`, this one among them, that `origin/main` "is declared to hold no rows (HOLDS_NONE) and holds 1827:
the declaration is stale, delete it", as the comment above the name said to do then. The check's self-check asks its
four questions about a declared base of a name of its own.

## Verification

- [x] Red first: the new tests against the helper as it was, seven of twelve failing, among them
      `test_a_project_made_now_is_seen_once_the_cache_forgets_that_it_was_not_there` (the old 50 seconds end before the
      stand-in's cache does).
- [x] `test_the_first_release_makes_seven_projects_in_seven_rounds_of_one_publisher`: a run before any publisher, then
      seven rounds, each adding the one project the last stop named: one exchange in each, the stop's words and its one
      project in rounds 1 to 6, the seventh green; and the form's refusal of a second pending publisher.
- [x] `test_a_later_release_exchanges_nothing`: a second release asks seven questions, exchanges nothing, waits for
      nothing.
- [x] `test_a_run_with_no_publisher_added_waits_the_cache_out_and_names_the_same_project_again`: the state the first
      rehearsal left on TestPyPI (`eess` there and empty, nothing pending).
- [x] The next rehearsal on TestPyPI: run 52202388421 on `main` at 1b63a4c5, 2026-12-28. The six projects the index
      lacked were made one in each round, each stop naming the next as this record says, and the ten wheels were
      uploaded with attestations; `eess-py==1.0.0` installed from test.pypi.org into a clean environment and judged a
      rule. On its way it met [bug 1066](./1066-a-pending-publisher-without-its-environment-stops-the-upload-halfway.md): a publisher added with no environment.
