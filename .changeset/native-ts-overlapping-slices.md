---
'@nielspeter/eess-ts': major
---

**Breaking:** a slice rule whose `assignedFrom()` globs give one file to two slices fails with a configuration finding (bug 0685), as do `layeredArchitecture()` and `boundaries()` over such layers. A file belongs to the first slice whose glob matches it, so a later slice whose glob matches it too never holds it, and a rule over that slice passed over its dependencies: `{ all: 'src/**', inner: 'src/a/b/**' }` left `inner` empty and `respectLayerOrder('inner', 'all')` passed, where the same globs in the other order reported the violation. The finding names each pair of slices, their globs, how many files both match and one of them, in either key order, so the order of the keys no longer decides the verdict; the rule's other findings are reported beside it.

To fix it, make the globs disjoint: narrow the broader glob (an extglob such as `src/!(a)/**` leaves a folder out) or merge the two slices. A definition whose globs match disjoint files reads as before.
