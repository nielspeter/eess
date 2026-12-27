# Bug 0942: eess-py works out again what an import reaches for each order of the roots

## Status

- **State:** Draft. Measured by a trial; not built.
- **Severity:** Low: a cost, never a verdict. About a sixth of the time and 200 MB of an import rule over dify; nothing on a project
  whose roots share no name.
- **Origin:** self-found. [Bug 0934](./fixed/0934-an-eess-py-import-rules-cost-grows-with-the-imports-times-the-test-folders.md),
  what is left once the roots are looked up.
- **Reported:** 2026-12-23

## Symptom

`modules(p).that().reside_in(…).should().not_import(modules_named("django"))` over dify (373 roots), the quick profile, the lookups
of [bug 0934](./fixed/0934-an-eess-py-import-rules-cost-grows-with-the-imports-times-the-test-folders.md) in place but for
the names a file has:

|                                                   | CPU    | peak     |
| ------------------------------------------------- | ------ | -------- |
| as it is                                          | 64.3 s | 2,624 MB |
| the given order asked first, the others as needed | 54.7 s | 2,422 MB |

The answer is the same, by its hash. On a project of nothing else (160 test folders, each with a `conftest.py` that takes a name through a
chain of 160 modules): 2.25 s and 0.19 s, 167 and 19 MB.

## Root cause

What an import finds, what a name means and what a file is asked are kept by the exact order of the roots they were asked under
(`Order`: the roots that come first). A file whose own name several roots hold is asked with its own root first, for that is
how pytest imports it, so everything it reaches is worked out again under that order, though nearly nothing it reaches turns on
which root comes first. 95 file names of dify are in several roots (`conftest` in 20):

| kept                        | answers | of so many | orders |
| --------------------------- | ------- | ---------- | ------ |
| what a module's name finds  | 77,660  | 23,118     | 640    |
| what a name in a file means | 288,736 | 151,295    | 601    |
| with the trial, the first   | 41,421  | 23,118     | 640    |
| with the trial, the second  | 174,997 | 151,295    | 430    |

## Fix

Not built. The trial, in `Modules::under_orders`: the question is asked under the given order first, and where the answer turned on no
question of which root comes first (`Resolver::turned_on`), it is the answer under every order. That is the claim
`under_orders` rests on already: whatever depends on the order goes through a question that is recorded.

One thing depends on the order and is recorded by nothing: **the sequence of a namespace package's folders**, which is the
sequence of the roots. `Modules::empty_of` reads the first of them. The trial marked such a name as a question each time a namespace
package of more than one folder was found; whether that is all is not shown.

## Verification

- [ ] The order of a namespace package's folders is recorded as a question, with a recorded case of two such folders in two roots.
- [ ] A law asks each recorded case both ways, every order asked and the given order first, and the answers are the same; and
      `random_rules.py` over a new seed.
- [ ] A test counts the answers worked out for files of one name in several roots: they do not grow with the roots.
