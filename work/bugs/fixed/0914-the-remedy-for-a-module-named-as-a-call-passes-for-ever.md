# Bug 0914: the remedy for a module named as a call passes for ever

## Status

- **State:** Fixed — 2026-12-23, beside task 42 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), on the branch `eess-py-report`.
- **Severity:** Medium — a false green, reached by following the finding's own `Fix:` line; the finding itself is right.
- **Origin:** self-found · the review of the filter `call()` ([plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), task 105), its finding 9
- **Reported:** 2026-12-23 · **Fixed:** 2026-12-23
- **Scope:** eess-py: `not_call` and `have_decorator` of a module's name, and the filter `call`, which asks the same function (merged from `eess-py` meanwhile).

## Symptom

`calls(p).should().not_call("subprocess")` over a file that calls `subprocess.run` is red, rightly: "`subprocess` is a module, which nothing
calls; name what it defines (`subprocess.…`)". Then:

```
Fix: Correct the name; where no environment is meant to hold it, declare it with .expect_missing('subprocess').
```

The module is there. With `.expect_missing("subprocess")` written all the same, the rule passes (measured through `check()`, 2026-12-23), and
goes on passing: a name declared missing expires once it names something, and a module never names a function.

## Root cause

`fault` in `native/crates/eess-py-native/src/defined.rs` gave every name that names nothing (`Is::Nowhere`) one remedy, whatever the
reason, and was silent for each of them that is declared missing.

On the branch this was found on, that is. Task 43 had already taken the declaration out of what this finding says to do, and
[bug 0857](./0857-expect-missing-is-accepted-for-a-module-that-exists.md) had made it expire where the module is there. Asked again on this branch,
`subprocess` was right, and modules that are not there were not:

| the rule asks who calls | why the module is not there                        | offered | declared                      |
| ----------------------- | -------------------------------------------------- | ------- | ----------------------------- |
| `subprocess`            | it is                                              | no      | has expired                   |
| `winreg`                | the standard library's, of another platform        | yes     | green over `winreg.OpenKey()` |
| `yaml`, `gone.sub`      | the project imports it, and nothing here holds it  | yes     | green over `yaml.load()`      |
| `yaml`                  | another finder of the environment may serve it     | yes     | green over `yaml.load()`      |
| `space.other`           | the namespace package `space` is there, without it | yes     | green over `space.other.go()` |
| `yaml.other`            | the installed package `yaml` is there, without it  | no      | green over `yaml.other.go()`  |

## Fix

That a name is a module's is an answer of its own, wherever the module is: the interpreter's list of the standard library says so, or an
import of the project's. Its remedy is to name what the module defines, and `.expect_missing()` of it is a finding: "has expired: `yaml` is a
module that the project imports".

The last two were found by the adopter's review of task 42, after this record had called the class closed: the import was asked for
only after every module over the name had been looked for, and a package that is there, or a part of one, answered before it. **Why there
is no other:** the import is now asked for before what holds the name is, so no answer about a package comes first. Of a called name there
are then three ways out, and each is told apart by its own test: it is a module that is found, one that an import of the project's names, or
neither; and only the third is offered the declaration.

What is then named, `yaml.load`, is a name that nothing here holds, and there the declaration is offered and right: a call of it is red by
the name it is written with, declared or not.

**The other places that offer the declaration**, each asked whether the name is truly held by nothing:

- a name of a package that is not installed, asked of its calls or its imports: held by nothing, and a violation stays red;
- a name with no dot that is no builtin, no module and imported by no file: the same;
- a module that another finder of the environment may serve: not known, and said so; a violation stays red;
- `modules_named("json.loads")`, a function: not offered (task 43). Written unasked it is green, and each run says that it was not
  checked: "`json.loads`, which the rule declares missing from `json`" (task 42). It stays so.

A name that is a module by nothing the project shows (`from gone import sub`, where `sub` may be a function as well) is still taken for a
name, and its declaration too.

## Verification

- [x] Red first, on the engine and the evaluator of task 42: the rows of the table, through `violations()` of the Python builder.
- [x] Twelve rules of the set `remedies` (`native/conformance/cases/py-rules/remedies/rules.json`), with `subprocess`, `winreg`, `missinglib`,
      `gone.queue`, `space.other` and `yaml.other`: each asked for as a call, and each declared missing besides.
- [x] The same where a finder of the environment may serve the module: `a_module_another_finder_may_serve_is_no_missing_name`.
- [x] The advice followed, for each of the twelve: the finding goes, and the rule is red on the call's line.
- [x] `.expect_missing()` is still offered for a name of a module that is not installed, and still taken: the remedies of
      `missinglib.load` and `gone.queue.push` declare them.

Deferred: none
