# Bug 1264: a rule of absence written from `src` passes over what is there

## Status

- **State:** Draft. Reproduced on eess-py 1.1.3 and on this branch, and in eess-ts on this branch. No red test is written.
- **Severity:** Medium. A pass that says nothing, where the rule was meant for the folder in `src`. The same text is right in a project whose code has moved into `src`, so it is not proved that it is wrong.
- **How often:** not counted.
- **Origin:** self-found · the review of [plan 1248](../plans/completed/1248-expect-missing-names-a-glob-and-a-layer.md)'s second pull request, 2026-12-30
- **Reported:** 2026-12-30

## Symptom

`src/shop/legacy/db.py` is there, and `src` is a source root.

```python
modules(p).that().reside_in("shop/legacy/**").should().not_exist()      # green
modules(p).that().reside_in("src/shop/legacy/**").should().not_exist()  # red: `shop.legacy.db` should not exist
```

The first may mean one of two things:

- **the code moved into `src`, and nothing is to come back at the old place.** The rule is right, and green is right.
- **`shop.legacy` is to be gone.** The author wrote the path as an import is written. The rule looks past `src/shop/legacy`, and says nothing.

eess-ts is the same: `modules(p).that().resideInFolder('shop/legacy/**').should().notExist()` is green with `src/shop/legacy/db.ts` there.

## Root cause

Nothing in the text of the rule, nor on the disk, tells the two apart. A glob that is written from a source root is a finding for a target, `files("shop/legacy/**")`, since [plan 1248](../plans/completed/1248-expect-missing-names-a-glob-and-a-layer.md): a ban on what is not there has a declaration to say so with. A selection has none.

The first form of that change made the rule of absence red too, with "have the project ignore the folder" as its way out. It was taken out before a release: it turned a rule red that is right, nothing lowers such a finding, and a project that ignores `src` has its code checked no longer.

## Fix

Not designed. What could answer it is a declaration on the selection, as `.expect_missing()` is on a target. Then the finding can ask for one of the two: write `src/shop/legacy/**`, or declare that the old place is meant. It turns rules red that are green, so it is for a release that may do that.

## Verification

- [ ] Red test written first. `a_rule_of_absence_stands_where_the_code_has_moved_into_the_source_root` in `native/crates/eess-py-native/tests/rests.rs` holds the first reading green, and has to stay so where it is declared.
