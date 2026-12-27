# Bug 1057: a link named through a wildcard is read as a name of what is not there

## Status

- **State:** Draft. Measured by a review; a design is needed, below.
- **Severity:** Low. A rule of absence is green where its glob reaches Python only through a link the walk does not follow, and is written with a wildcard in the link's name. It needs a link and a wildcard at once; the same glob with the link's name written out is red. Nothing behind such a link is judged under the link's name.
- **Origin:** review · split from [bug 1053](fixed/1053-three-dead-globs-about-a-folder-left-out-are-read-as-names-of-nothing.md), its third row, 2026-12-27
- **Reported:** 2026-12-27

## Symptom

A link `link` to a folder, and `except_handlers(p).that().reside_in(glob).catch_broadly().should().not_exist()`:

- `link/**` and `link`: red, "it names `link`, a symbolic link to …".
- `l*/**` and `lin?/**`: green, "a segment is misspelt, or names what is not there".
- `link\lib\**`: green too, the link and the separator together: the glob with its `\` written as `/` is not compared
  with a link's name.

## Root cause

`globs::why_dead` says a link's fault only where the glob's text is the link's path or begins with it and a `/`: a
comparison of two texts.

## Why it was not built with the rest of that bug

The glob's reader cannot be asked about a link by its name alone. `link/lib/**`, which the comparison of texts catches,
does not match the path `link`; and `l*/**` does not match it either, for after a name that ends in a star the reader
lets `/**` match nothing less than a name. Whether a glob could match under a folder by its text is the reading that was
wrong three times ([bug 1055](1055-a-dead-glob-walks-every-folder-left-out-whatever-it-names.md)).

## Fix (not designed)

Ask the reader of the paths behind the link, written from the link's name. For a link to a folder the walk enters
elsewhere those are kept files, and no disk is read. For a link that is not followed (its target outside the project or
left out) they are known only by a walk of the target: a new walk on which a verdict rests, so it is bounded and answers
the uncertain side where it gives up
([ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md) clause 1), which would make a link
to a very large folder outside the project the red that that bug already describes. That cost is the decision.

## Verification

- [ ] When fixed: `l*/**` and `lin?/**` are red beside a link whose target holds Python, and green beside one whose target holds none; a recorded rule holds each.
