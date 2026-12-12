---
'@nielspeter/eess-ts': major
'@nielspeter/eess-crossvalidate': major
---

**Breaking (@nielspeter/eess-ts, @nielspeter/eess-crossvalidate):** a path glob reads a path by its names from its roots, never by the folders the checkout sits under, and a leading `!` negates over all of them.

- **A `!` negates over every name of a path.** `'!g'` holds for a path where `g` matches none of its names. Each name was negated alone, so `'!src/**'` held for every path (no absolute path starts with `src/`) and excluded nothing, and `'!**/deep/**'` excluded `deep/` only where no folder above the project began with a dot. `resideInFolder('!src/**')` now selects no file in or under `src/`, and eess-crossvalidate's `scope: '!**/deep/**'` leaves `deep/` out wherever the project is checked out.
- **A path is named from its roots:** the tsconfig's directory; the repository root, for a `'**/'`-led glob; and each root's own folder name, for a `'**/'`-led glob (`'**/clean/**'` selects `/clean/src/ok.ts` of a project loaded from `/clean/tsconfig.json`). A file's absolute path is one of its names only outside every root the glob reads, or for an absolute glob (`'/abs/**'`). In a checkout at `~/src/app`, `resideInFile('**/src/**')` selected every file; it now selects the files of a `src/` folder inside the repository. This holds for every path glob (`resideInFile`, `resideInFolder`, `havePathMatching`, the presets' `include`, slices, the smells' `inFolder` and `ignorePaths`, eess-crossvalidate's `scope`) and for import targets alike (`importFrom`, `notImportFrom`, `onlyImportFrom`, `dependOn`, `onlyHaveTypeImportsFrom`: the resolved file by these names, and a bare specifier as written).
- **A dead negated folder glob is diagnosed as one that matches nothing**, as `'!**/src/**'` is: `resideInFolder('!src/**')` over a project whose code all lives in `src/` is told why it selects nothing, not that it "matches a FILE".

A rule that leaned on a folder above the repository names the folder from the repository instead (`'**/apps/api/**'`), or uses an absolute glob. See "How a path glob is matched" in `docs/core-concepts.md` and the migration page.
