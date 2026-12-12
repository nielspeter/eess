---
'@nielspeter/eess-ts': major
---

A `.ts`, `.mts` or `.cts` file's `// eess-exclude` waivers are read behind a parse of the file as TypeScript (bug 0668). The literals were masked from a parse of every file as TSX, so in a `.ts` file a generic arrow (`<T>(x: T) => x`) or a type assertion (`<T>value`) opened JSX text that swallowed every waiver after it, and a nested `eess-exclude-start` could lose its end. Those waivers now apply. A `.tsx` or JavaScript file is still read with JSX. A file whose parse made TypeScript's own walk throw (`super<T>` with no call after it, a merge-conflict marker in JSX text) failed the check; its waivers are read now.
