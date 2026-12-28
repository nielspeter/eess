# Bug 1089: `eess check --help` is refused as an unknown option, by a message that says to use `--help`

## Status

- **State:** Draft. Reproduced on eess-py 1.0.0 as released (`eess` 1.0.6, from PyPI, Python 3.13).
- **Severity:** Low. A message: nothing is judged. It is the first thing typed after the first rule runs, and the answer contradicts itself.
- **Origin:** inbound · the adoption of eess-py 1.0.0 in a second Python adopter's project, 2026-12-28; verified here
- **Reported:** 2026-12-28

## Symptom

```
$ eess --help
Usage: eess check [--format terminal|json|github|auto] [--baseline <file>] <rules.py>...
…                                                                                         exit 0
$ eess check --help
Error: Unknown option "--help". Use --help for usage.                                     exit 1
$ eess baseline --help
Error: Unknown option "--help". Use --help for usage.                                     exit 1
$ eess check -h
Error: Unknown option "-h". Use --help for usage.                                         exit 1
```

## Reproduction

In a new, empty folder:

```bash
uv venv -q --python 3.13 && uv pip install -q eess-py==1.0.0
for arguments in "--help" "check --help" "baseline --help" "check -h"; do
  .venv/bin/eess $arguments; echo "exit $?"
done
```

## Root cause

`main` (`packages/core/python/src/eess/_cli.py:71`) prints the usage only where `--help` or `-h` is the whole command
line. After a command, each argument that starts with `-` and is no option of that command is refused
(`packages/core/python/src/eess/_cli.py:97`), `--help` among them. `eess-ts` reads `--help` and `-h` wherever they
stand (`packages/ts/src/cli/index.ts:95`).

## Fix

Not built. `--help` and `-h` after a command print the usage and exit 0, as before one.

## Verification

- [ ] Red test written first: `eess check --help`, `eess baseline --help` and `eess check -h` print the usage and exit 0; red today.

Deferred: none
