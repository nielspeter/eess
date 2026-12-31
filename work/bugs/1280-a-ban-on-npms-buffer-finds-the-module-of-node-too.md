# Bug 1280: a ban on npm's `buffer` finds `node:buffer` too

## Status

- **State:** Draft. Reproduced through the public door on the packages of eess-ts 1.5.0.
- **Severity:** Low. A rule can go red for the module of Node where the project's own package is meant. Of 91 `package.json` files at hand none asks for a package of such a name.
- **Origin:** self-found, by rules made over a project in which each name is two things
- **Reported:** 2026-12-31

## Symptom

Where the nearest `package.json` asks for npm's `buffer`, the two names are two things: an import of `buffer` is the package, and one of `node:buffer` is Node's. The rule is read so one way only. Two files, each importing one of the names:

| the rule                       | `from 'buffer'` | `from 'node:buffer'` |
| ------------------------------ | --------------- | -------------------- |
| `notImportFrom('node:buffer')` | not found       | found                |
| `notImportFrom('buffer')`      | found           | found                |
| `notImportFrom('buffer/**')`   | found           | found                |

The first row is as it should be. The second and the third found `from 'buffer'` alone in 1.4.0 of `eess-ts`. The same goes for `notImportFrom('events')` where `events` is a key of `paths` that leads to a file of the project. `'events/**'` is right there: it is a path of the project's ([bug 1279](./fixed/1279-a-ban-on-the-folder-events-is-red-for-node-events.md)).

The changelog of 1.5.0 says it: "A ban on `'buffer'` still finds `from 'node:buffer'` there."

## Root cause

[Bug 1240](./fixed/1240-a-ban-on-fs-passes-node-fs-and-the-other-way.md) made `fs` and `node:fs` one module, but for a bare name that is a package or an alias. It asks that of the import. A glob is not asked: the import of `node:buffer` has the second name `buffer`, and the glob `buffer` meets it.

It was decided so there, and `packages/ts/tests/a-module-of-node-has-two-names.test.ts` holds it: "is found by its name, with the module of Node". A reader who writes `'buffer'` in such a project may mean either.

## Fix

Not built. `node:buffer` has no second name in a file whose `buffer` leads elsewhere, as `buffer` has none there now. That goes back on what the test states, so it is a decision first: a ban on `buffer` that is meant for both must then name both.

## Verification

- [ ] Red test written first, through the public door: the three rows above, with the second and the third finding `from 'buffer'` alone.
- [ ] The same for `'events'` where it is a key of `paths`.
