# Bug 1053: three dead globs about a folder left out are read as names of what is not there

## Status

- **State:** Draft. Measured by a review on the pull request's head, not reproduced by its author, not designed.
- **Severity:** Medium: each is a rule of absence that is green where its glob is about Python the walk leaves out, which is the pass that the selector fault exists to stop. Older than task 107: the three paths of `why_dead` are the same lines before its pull requests.
- **Origin:** review · the enforcement review of the second pull request of task 107 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md), its first small finding, 2026-12-27
- **Reported:** 2026-12-27

## Symptom

A rule of absence, `….that().reside_in(glob).….should().not_exist()`, passes with `declaredEmpty: true` where the glob is
about a folder the walk leaves out that holds Python, and where the same glob written rightly is the selector fault. None
is a false pass about code that is judged, for what lies there is never judged: each is a selector that eess-py holds the
evidence against and does not use. Measured by the second look of that review, on the head of the pull request (a venv
`env` with a handler in `env/lib/site.py`, a link `link` to it), ranked by how often an author writes the shape:

| rank | shape                                  | green                                         | its red twin                                     | why it is not seen                                                      |
| ---- | -------------------------------------- | --------------------------------------------- | ------------------------------------------------ | ----------------------------------------------------------------------- |
| 1    | a folder left out, named without `/**` | `env`, `env/`, `env/lib`, `node_modules`      | `env/**`; and `app/domain` for a kept folder     | "it names a folder" is asked of the folders of kept files only          |
| 2    | a folder left out, written with `\`    | `env\lib\**`, `env\**`, `node_modules\p\y.py` | `env/lib/**`; and `app\domain\**` for kept files | the separator fault is asked of kept files only                         |
| 3    | a link, named through a wildcard       | `l*/**`, `lin?/**`                            | `link/**` and `link`                             | a link is the fault only where the glob begins with its name as written |

The first is the family's folder fault and the commonest mistake (`reside_in("node_modules")`); the second is the reading
that kept files already get; the third needs a link and a wildcard at once. They are next after that pull request, as one:
the folder, separator and link questions asked of what the walk left out as of what it kept.

## Root cause (by reading)

`globs::why_dead` asks three of its faults of what the walk kept, and names a link by comparing texts. A glob that would
be at fault for a kept folder is a name of what is not there for one left out.

## Fix (not designed)

Each fault asked of the folders left out as of the kept ones, through the glob's reader and never by comparing texts.

## Verification

- [ ] When fixed: each row above is red with a finding that names the folder, a recorded rule holds each, and each was red-first.
