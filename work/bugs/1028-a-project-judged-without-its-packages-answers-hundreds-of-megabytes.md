# Bug 1028: a project judged without its packages answers hundreds of megabytes

## Status

- **State:** Draft. Measured on one project, not designed.
- **Severity:** Medium: a cost, never a verdict. Each finding is right, and the run's note already says what to do ("run the rules where their packages are installed", `native/crates/eess-py-native/src/judge/rests.rs:307`). But on a large project the answer of one rule is 108 to 258 MB, and the reader gets 75,000 findings where one sentence would do. How much memory `eess check` holds for it was not measured: the 5.3 GB below is the peak of the measurement's own process.
- **Origin:** self-found · [spike 1027](../spikes/1027-where-the-time-and-the-memory-of-eess-pys-rules-go.md), 2026-12-26
- **Reported:** 2026-12-26

## Symptom

Seen on one project only: the largest project of the corpus that the wide comparisons are run over (6,558 Python files
with facts), which is kept outside the repository. Judged at `eess-py` cf772243 with the environment of a bare CPython
3.12.15, its standard library and an empty `site-packages`, so that it holds none of the project's packages; a release
build, each rule its own request on one handle, sent by an example that is not committed:

| rule                             | findings | the answer | CPU            |
| -------------------------------- | -------- | ---------- | -------------- |
| `modules` free of cycles         | 74,833   | 108 MB     | 10.9 to 11.3 s |
| `modules` not importing a module | 77,940   | 114 MB     | 9.8 to 10.2 s  |
| `calls` not calling a function   | 82,986   | 122 MB     | 7.8 to 9.9 s   |
| `references` not reading a name  | 176,863  | 258 MB     | 16.9 to 21.7 s |

The example's process peaks at 5,277 MB over eight rules. It drops each answer before it asks the next rule, but an
allocator does not give back what was freed, so that peak is what the process had after the read (about 1,740 MB) and what
its largest rule needed on top; it is not shown to be what `eess check` would hold. The same rules on Django with its
packages installed answer 167 to 1,904 findings and peak at 903 MB.

To see it again without that project: any project of a few thousand files that imports many packages, judged by an
interpreter that has none of them installed, with a rule of `calls` or `references`.

## Root cause (by reading, not shown)

Each import of a package nothing holds is a cause where a verdict may depend on it, and each cause is a finding with its
place and its lines. Nothing folds the causes of one missing package into one, and nothing stops at a number.

## Fix (not designed)

To decide from the family's way with one misconfiguration told many times (the kernel's fold of configuration findings),
and from what a reader does with the answer: the packages that are missing, each once, with how many places depend on it.

## Verification

- [ ] When fixed: a project whose packages are not installed answers a number of findings that grows with the packages it lacks, not with the places that import them, and a test holds it.
