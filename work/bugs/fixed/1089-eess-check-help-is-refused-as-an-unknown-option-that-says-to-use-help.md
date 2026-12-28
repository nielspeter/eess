# Bug 1089: `eess check --help` is refused as an unknown option, by a message that says to use `--help`

## Status

- **State:** Fixed — 2026-12-28, on the branch `fix-what-a-run-says`. Reproduced first on eess-py 1.0.0 as released (`eess` 1.0.6, from PyPI, Python 3.13); the tests red on that release, green on the branch.
- **Severity:** Low. A message: nothing is judged. It is the first thing typed after the first rule runs, and the answer contradicts itself.
- **Origin:** inbound · the adoption of eess-py 1.0.0 in a second Python adopter's project, 2026-12-28; verified here
- **Reported:** 2026-12-28 · **Fixed:** 2026-12-28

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

The pointers are to the code as fixed; the sentences say what it did before.

`main` (`packages/core/python/src/eess/_cli.py:115`) printed the usage only where `--help` or `-h` was the whole command
line. After a command, each argument that starts with `-` and is no option of that command is refused, `--help` among
them. `eess-ts` reads `--help` and `-h` wherever they stand (`packages/ts/src/cli/index.ts:95`).

## Fix

`--help` and `-h` are read wherever they stand on the line, before anything else is asked of it
(`packages/core/python/src/eess/_cli.py:119`): after a command they print that command's help, else the whole usage,
and exit 0. No rule file is loaded. An option that takes a value does not take `--help` or `-h` for it:
`eess baseline --output -h` and `eess check --baseline --help` print the help, where 1.0.0 took `-h` for the file's
name and wrote a baseline called `-h`. `eess-ts` has it so, and a file of that name is still given as `--output=-h`.

The usage is written from the table the parser reads (`COMMANDS`, `packages/core/python/src/eess/_cli.py:53`): each
option has the value it takes and the line that says it there, and `OPTIONS` is that table's names. The whole usage
gained `--format`'s own line, which it had only in the command's first line, a line for `-h, --help`, and
`eess <command> --help` among its examples.

## Verification

- [x] Red test written first: `eess check --help`, `eess baseline --help` and `eess check -h` print the usage and exit 0; red on the release (`packages/core/python/tests/test_command.py`, `test_help_is_printed_wherever_it_is_asked_and_is_no_error`, 8 of its 10 lines, and `test_help_of_a_command_is_printed_by_the_command_itself`), green on the branch.
- [x] The usage is true to the parser: `test_the_usage_says_every_option_the_parser_takes_and_no_other` reads `OPTIONS` and fails where an option has no line, or a command's help names another command's option.

Deferred: none
