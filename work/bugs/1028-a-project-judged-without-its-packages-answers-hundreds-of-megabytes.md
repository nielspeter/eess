# Bug 1028: a project judged without its packages answers hundreds of megabytes

## Status

- **State:** Draft. Measured, not designed.
- **Severity:** Medium: a cost, never a verdict. Each finding is right, and the run's note already says to run the rules where the packages are installed. But on a large project the answer of one rule is 108 to 258 MB and eight rules peak at 5.3 GB, which a continuous integration runner of 7 GB may not survive, and the reader gets 75,000 findings where one sentence would do.
- **Origin:** self-found · [spike 1027](../spikes/1027-where-the-time-and-the-memory-of-eess-pys-rules-go.md), 2026-12-26
- **Reported:** 2026-12-26

## Symptom

The largest project of the corpus (6,558 Python files), judged with an environment that holds none of its packages, one
handle, a release build:

| rule                             | findings | the answer | CPU            |
| -------------------------------- | -------- | ---------- | -------------- |
| `modules` free of cycles         | 74,833   | 108 MB     | 10.9 to 11.3 s |
| `modules` not importing a module | 77,940   | 114 MB     | 9.8 to 10.2 s  |
| `calls` not calling a function   | 82,986   | 122 MB     | 7.8 to 9.9 s   |
| `references` not reading a name  | 176,863  | 258 MB     | 16.9 to 21.7 s |

The process peaks at 5,277 MB over eight rules. The same rules on Django with its packages installed answer 167 to 1,904
findings and peak at 903 MB.

## Root cause (by reading, not shown)

Each import of a package nothing holds is a cause where a verdict may depend on it, and each cause is a finding with its
place and its lines. Nothing folds the causes of one missing package into one, and nothing stops at a number.

## Fix (not designed)

To decide from the family's way with one misconfiguration told many times (the kernel's fold of configuration findings),
and from what a reader does with the answer: the packages that are missing, each once, with how many places depend on it.
