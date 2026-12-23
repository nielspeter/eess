---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
'@nielspeter/eess-crossvalidate': patch
---

A project that holds a source file eess-ts cannot read is now refused, and every rule over it fails
(bugs 0910 and 0945). Up to 1.0.5 such a file was in the project with nothing in it: every rule passed
over its code, nothing said so, and `eess-ts check` exited 0.

**A check that was green can turn red, though you changed nothing.** Who is affected: a project that holds

- a file the user who runs eess-ts may not read, whether `files` or `include` in the tsconfig takes it in
  or only an import or a reference reaches it;
- a file the tsconfig takes in, in a folder that user may list but not enter;
- a file whose name is not UTF-8;
- a name in the tsconfig's `files` that is not there, or that is a folder.

`tsc` fails on most of these (`TS6053`), but not on all: it accepts `import './x.js'` over a file it cannot
read. An import of a file that is not there is as before, and so is a package's file in `node_modules`.

The failure names the file, says what the system says, and what to do:

```
no-eval could not be judged, so it enforced nothing in this run: … this project holds a source file that
cannot be read, so no rule can judge the project: EACCES: permission denied, open '/app/src/pay.ts'
```

`eess-ts check` reports it once for each rule and exits 1. `.check()`, `.warn()`, `.violations()`, the
presets and `collectViolations` throw an `ArchConfigError`, and so do eess-crossvalidate's bindings that
read a TypeScript project. It cannot be waived, no baseline takes it, and `--changed` keeps it.

**What to do now:** upgrade and run your checks. Where one fails this way, do what its `Fix:` line says:
let the user who runs eess-ts read the file, rename it, correct `files`, or take the file out of the
project: in the tsconfig, and in what imports it. Then read the findings: a rule may have one in that file
that was never shown.

Two smaller changes come with it, both as `tsc` does it. A name in `files` with no extension (`"src/app"`)
is the file with `.ts`, `.tsx` or `.d.ts` added. A named pipe with a source file's name is passed over;
the run used to wait on it for ever.
