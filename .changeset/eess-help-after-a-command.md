---
'@nielspeter/eess': patch
---

`eess check --help`, `eess baseline --help` and `-h` anywhere on the line print help and exit 0. Before, they were refused as an unknown option by a message that said to use `--help`. `eess baseline --output -h` and `eess check --baseline --help` print help too, where 1.0.0 took `-h` for the file's name; a file of that name is given as `--output=-h`. Each command prints its own help; `eess --help` prints every command's, now with a line for `--format`. Only the Python package's command changes: nothing an npm consumer of `@nielspeter/eess` can observe.
