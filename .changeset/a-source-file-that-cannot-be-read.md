---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
'@nielspeter/eess-crossvalidate': patch
---

A project whose tsconfig takes in a source file eess-ts cannot read is now refused, and every rule over
it fails (bug 0910). Up to 1.0.5 such a file was in the project with nothing in it: every rule passed
over its code, nothing said so, and `eess-ts check` exited 0.

**A check that was green can turn red, though you changed nothing.** Who is affected: a project whose
tsconfig, by `files` or `include`, takes in

- a file the user who runs eess-ts may not read, or whose folder that user may not enter;
- a file whose name is not UTF-8;
- by `files`, a file that is not there, or a folder.

`tsc` fails on each of these too (`TS6053`), so a project `tsc` accepts is not refused.

The failure names the file, says what the system says, and what to do:

```
no-eval could not be judged, so it enforced nothing in this run: … this project holds a source file that
cannot be read, so no rule can judge the project: EACCES: permission denied, open '/app/src/pay.ts'
```

`eess-ts check` reports it once for each rule and exits 1. `.check()`, `.warn()`, `.violations()`, the
presets and `collectViolations` throw an `ArchConfigError`, and so do eess-crossvalidate's bindings that
read a TypeScript project. It cannot be waived, no baseline takes it, and
`--changed` keeps it.

**What to do now:** upgrade and run your checks. Where one fails this way, do what its `Fix:` line says:
let the user who runs eess-ts read the file, rename it, correct `files`, or take the file out of the
project in the tsconfig. Then read the findings: a rule may have one in that file that was never shown.

**Not covered yet:** a file the tsconfig does not take in, and only an import or a reference reaches. If it
cannot be read, rules still pass over it and say nothing (bug 0945).

Two smaller changes come with it, both as `tsc` does it. A name in `files` with no extension (`"src/app"`)
is the file with `.ts`, `.tsx` or `.d.ts` added. A named pipe with a source file's name is passed over;
the run used to wait on it for ever.
