---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
'eess-py': patch
---

**`eess-ts baseline` and `eess baseline` no longer empty your baseline when a run could not judge** (bug 1163). With one source file half written, eess-ts judges no rule, and eess-py none of those that select the file, so the findings you had accepted there are not found. The command took that for "all mended" and wrote the file without them: `Baseline updated: 1 → 0 entries`. The next `check --baseline` then failed on every one of them, and the list was gone unless git had it.

Now the file is left as it is, the command says so and exits 1, as it did:

```
Baseline NOT written: arch-baseline.json is as it was, 12 entries. No rule was judged, so nobody knows what there is to accept. Fix what is listed here, then write the baseline again:
```

The same where only some of the rules could not be judged and the file would lose entries: they may be missing for that alone. That is a rule refused for a file it cannot read, one that examined nothing or could not tell of something it examined, and a rule file that did not load. Where the file would lose none, what the other rules found is written, as before, and so it is where the command only has a waiver without a reason to complain of. A finding that is mended leaves the file at the next run in which everything was judged.

Who is affected: a script that runs `baseline` over a project with something that cannot be judged, and reads the file after exit 1. A file that would have lost entries is as it was. Where there was no file, there is none if every rule was refused; if only some were, or a rule file did not load, there is one of what the other rules found, which can be 0 entries. It accepts nothing but those.
