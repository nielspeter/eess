# Bug 1106: no page says what `resolveDirectories` does, and the finding does not say where to write it

## Status

- **State:** Draft. Reproduced on eess-md 1.0.6 as released, in Python (`eess` 1.0.6, `eess-binding` 1.1.0, from PyPI, Python 3.12) and in Node (`@nielspeter/eess-md` 1.0.6 from npm, Node 24), on an invented project; the pages read as they stand on `eess-py-next`.
- **Severity:** Low. Documentation and one message. What the rule does is decided and right: a link to a folder is a finding unless the rule says a folder is a page. The author who meets it is not told that, nor how to say it.
- **Origin:** inbound · a second Python adopter's run of eess-md 1.0.6 over its Markdown documents, 2026-12-28, which asked "is a link to a folder meant to fail?"; verified here on an invented project
- **Reported:** 2026-12-28

## Symptom

A document links two folders that exist, one with a `README.md` in it and one without, and one that does not:

```
docs/guide.md      See [the harbour](../servers/harbour/), [the pier](../servers/pier/), [the pier again](../servers/pier) and [gone](../servers/quay/).
servers/harbour/README.md
servers/pier/pier.py
```

`links(c).that().are_internal().should().resolve()`, in Python:

```
  broken link: "../servers/harbour/" does not resolve to a file in the repo — "servers/harbour" is a real directory; this check runs with resolve_directories off
  broken link: "../servers/pier/" does not resolve to a file in the repo — "servers/pier" is a real directory; this check runs with resolve_directories off
  broken link: "../servers/pier" does not resolve to a file in the repo — "servers/pier" is a real directory; this check runs with resolve_directories off
  broken link: "../servers/quay/" does not resolve to a file in the repo
```

Node says the same of the first three, with `resolveDirectories`. With `.resolve(resolve_directories=True)` only the
fourth is left.

**It is decided, and it is not a defect of the rule.** A link to a folder is accepted only where the rule says so,
because whether a folder is a page turns on who publishes the documents: github.com shows a folder as a listing (and
its `README.md`, where it has one), a static site has no page for a folder without an index
([bug 0086](./fixed/0086-links-to-directories-do-not-resolve.md), which made the option;
[bug 0137](./fixed/0137-directory-link-violation-does-not-say-why.md), which made the message say "is a real
directory"). The default is the strict one, with or without a trailing slash, and whether or not the folder holds a
`README.md`. This repository's own gate turns it on for its records and leaves it off for its published site.

What is wrong is that the author cannot learn that:

- `docs/markdown.md` names `resolveDirectories` once, in a list of five options (`docs/markdown.md:324`), and says of
  none of them what it does. The table of what `resolveLink()` answers has a row `directory`
  ("no candidate is a file, but one names a real directory") and no word on how a rule accepts it.
- `docs/python.md` does not name `resolve_directories`, nor any option of `.resolve()`.
- The finding has no `Fix:` line. Its message names the option and not where it is written
  (`.resolve(resolve_directories=True)`), nor why it is off. The adopter quoted the first half of the message, "does
  not resolve to a file in the repo", and asked whether it was meant.

## Reproduction

In a new, empty folder:

```bash
uv venv -q --python 3.12 && uv pip install -q eess-md==1.0.6
mkdir -p docs servers/harbour servers/pier
printf '# Harbour\n' > servers/harbour/README.md
printf 'PORT = 1\n' > servers/pier/pier.py
printf '# Guide\n\nSee [the harbour](../servers/harbour/), [the pier](../servers/pier/), [the pier again](../servers/pier) and [gone](../servers/quay/).\n' > docs/guide.md
cat > rules.py <<'EOF'
from eess_md import corpus, links

c = corpus(roots=["docs/**/*.md"])
RULES = [
    links(c).that().are_internal().should().resolve().rule(id="docs/links", because="a link leads somewhere"),
]
EOF
.venv/bin/eess check rules.py --format terminal; echo "exit $?"      # four findings, three of them of a real directory
sed -i 's/should().resolve()/should().resolve(resolve_directories=True)/' rules.py
.venv/bin/eess check rules.py --format terminal; echo "exit $?"      # one finding, of the folder that is not there
```

## Root cause

A link whose target is a folder is reachable only under the option
(`native/crates/eess-md-native/src/resolve.rs:1965`), which a rule's plan sets
(`native/crates/eess-md-native/src/judge.rs:999`) and which is off unless it does. The message is made at
`native/crates/eess-md-native/src/resolve.rs:2065`, with the option's name in the host's spelling and no remedy; the
condition gives the finding no suggestion. The pages were written for a reader who has the TypeScript types open,
where the option carries its own comment (`packages/md/src/model/resolve-link.ts:48`).

## Fix

Not written; the direction only.

- `docs/markdown.md` says, where it lists the options, what each does, and for this one: off by default; on where the
  documents are read on a forge, which shows a folder; off for a site that has no page for one.
- `docs/python.md` shows `.resolve(resolve_directories=True)` in its Markdown part.
- The finding of a real directory has a `Fix:`: link a file in the folder, or, where the documents are read on a forge,
  `.resolve(resolve_directories=True)` (in the host's spelling).

## Verification

- [ ] `docs/markdown.md` says what each option of `.resolve()` does.
- [ ] `docs/python.md` names `resolve_directories`.
- [ ] Red test written first: the finding of a link to a real directory carries a `Fix:` that names how the option is written in the host's spelling; red today, it has none. The recorded cases whose words move are re-recorded by their oracle.

Deferred: none
