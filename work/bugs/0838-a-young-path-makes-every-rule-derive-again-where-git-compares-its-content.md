# Bug 0838: a young path makes every rule derive again, where git compares its content

## Status

- **State:** Draft. Measured; not designed.
- **Severity:** Low: a cost, never a verdict. Measured on the environment right after an install; since [bug 0832](./fixed/0832-a-first-host-read-misses-a-change-made-just-after-the-host-began.md)'s
  narrowing the environment is read for every rule by design (once per `eess check` run), and what remains is the roots:
  a root input changed less than two seconds before a derivation (a manifest saved, then a rule run at once) makes the
  roots derived again for each rule until it settles.
- **Origin:** self-found. Measuring the cold first run of #399 after
  [bug 0832](./fixed/0832-a-first-host-read-misses-a-change-made-just-after-the-host-began.md).
- **Reported:** 2026-12-19

## Symptom

On the twenty-member trial's 13 rules, a cold `eess check` run right after an install, five alternating rounds against
`df6b2909` at load 1.7 to 1.9 on 12 cores, with the same findings:

| install                        | before, CPU | after, CPU  |
| ------------------------------ | ----------- | ----------- |
| no bytecode compiled           | 1.39–1.78 s | 1.65–1.83 s |
| with `--compile-bytecode` (uv) | 1.36–1.46 s | 1.59–1.65 s |

About 0.2 s more. One counted cold run: the roots derived once (0.044 s), the environment 13 times (0.223 s), 24
`derived` asks (0.020 s), the engine's 13 requests 1.31 s as before.

## Reproduction

Install a build into a venv, then run `eess check` at once: the environment is derived for every rule until two seconds
have passed since the install.

## Root cause

The kernel's racily-clean rule (`native/crates/eess-kernel-native/src/stamp.rs`): a stamp younger than two seconds
when the read began never vouches for what was read, since a second change within a coarse clock's grain would leave it
as it was. Right after an install the venv's site folder is that young, so the environment's derivation never holds
and is made again for each rule. The whole cold run lies within the two seconds.

## Fix

Not designed. Git compares the content of a racily-clean entry instead of trusting its stamp.
The numbers above were taken before the environment stopped being held; they stand for the size of the cost. The analogue here: where a
stamp is young, compare what the path holds (a folder's entries, a file's bytes or digest) with what the host read. That
is a change to the kernel's rule for a read, for every dialect that holds a read, and needs a design first.

## Verification

- [ ] The cold first run measured as above, the gap down to the environment's first derivation.
