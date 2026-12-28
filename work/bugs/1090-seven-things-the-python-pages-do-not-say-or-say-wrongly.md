# Bug 1090: seven things the Python pages do not say, or say wrongly

## Status

- **State:** Draft. Each of the seven checked on 2026-12-28 against `packages/py/README.md`, `docs/python.md` and `docs/violation-reporting.md` as they stand on `eess-py-next`, and against eess-py 1.0.0 as released where a behaviour is claimed.
- **Severity:** Low. Documentation: one sentence says the opposite of what eess-py does, six things are not said. No runtime effect.
- **Origin:** inbound · the adoption of eess-py 1.0.0 in a second Python adopter's project, 2026-12-28; each checked here
- **Reported:** 2026-12-28

## Symptom

1. **`docs=` and `imperative=` of `.rule()` are in no Python page.** `packages/py/README.md:135` gives a rule's words as
   `.rule(id=…, because=…, suggestion=…)`, and `docs/python.md` uses those three. The builder takes five
   (`packages/core/python/src/eess/_builder.py:71`: `id`, `because`, `suggestion`, `docs`, `imperative`). `docs` is
   printed as a `Docs:` line and is in GitHub's annotation; for a rule that rests on a sentence of the project's own
   documents it is what makes a failure an instruction with a source. The adopter found it with `help()`. `imperative`
   is read by no command of Python's: the page says neither where it is read nor that nothing reads it yet.
2. **`docs/violation-reporting.md:275` says a waiver in a `.py` file is not read.** "In any other file, such as
   `.feature`, `.yml`, `.mmd` or `.py`, no directive is read, so a finding there cannot be waived and stays red."
   eess-py reads `# eess-exclude <id>: <reason>` in a `.py` file, as `packages/py/README.md:262` documents, and the run
   lists what it waived (measured: "1 finding suppressed by inline # eess-exclude comments"). The page is where a search
   for "exclude" lands.
3. **Nothing says which paths a baseline stores, or from where.** Under "A rule over what already breaks it"
   (`docs/python.md:1085` and the lines beside it) the file's `root` is not named. Measured: inside a git repository
   each entry's file is written from the repository's root, whichever folder the command runs in and whatever
   `project()` is given. That decides whether CI may run the command from another folder than the developer did, and is
   worth a sentence. Outside a repository it is otherwise, and wrong:
   [bug 1087](./1087-a-baseline-written-outside-a-git-repository-holds-absolute-paths.md).
4. **The folder the command runs in decides whether GitHub's annotations land, and nothing says so.**
   `--format github` writes `file=` as the path from the working folder (measured: `::error file=lending/loans.py,…` from
   a project in a subfolder `service/` of its repository, where GitHub needs `service/lending/loans.py`).
   `packages/py/README.md:67` says to run "From the project's root". A project whose Python lies in a subfolder of its
   repository gets annotations that point at no file. The README's remedy for an editor,
   `project(str(Path(__file__).parents[2]))` and a run from the repository's root, is the remedy here too, and is not
   said beside `--format github` (`packages/py/README.md:86`).
5. **`uv add --dev eess-py` is the only form shown** (`packages/py/README.md:36`). A project whose CI installs named
   groups (`uv sync --group test`) wants `uv add --group test eess-py`; `dev` works because uv installs it by default,
   and is left out by `--no-dev` and `--no-default-groups`. One clause.
   ([Bug 1084](./1084-the-readme-does-not-say-that-uv-sync-removes-an-eess-py-installed-with-uv-pip.md) is the README's
   other install gap.)
6. **"The rule that looked at least" reads as a warning where it is the right answer.** `packages/py/README.md:243`
   says "a filter that is too narrow shows here". For a rule about one module, "1 of the 214 Python files read" (the
   adopter's figure) is as it should be, on every run. The page does not say that the line is information, nor when it
   is a red flag: zero, or fewer than the glob should match.
7. **Nothing says that a glob takes alternatives in braces.** `do_not_reside_in("lending/desk.py", "lending/shelf.py")`
   raises Python's own `TypeError` (the filter takes one glob, as every dialect's does), and the adopter chained
   `.and_().do_not_reside_in(…)` three deep. `do_not_reside_in("lending/{desk,shelf}.py")` says it in one step
   (measured: it passes, and goes red on a planted import). No page shows a brace.

## Reproduction

Read the lines named. For 2: a `.py` file with `# eess-exclude <id>: <reason>` above a finding of the rule `<id>`, and
`eess check`. For 4: a project in a subfolder of a git repository, `eess check rules.py --format github` from the
subfolder. For 7: the two calls above.

## Root cause

1, 3, 4, 5, 6 and 7 were never written. 2 was true of the kernel's own lexer when it was written and is not true since
a dialect lends the kernel its comments
([ADR-012](../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md)); the page was not changed with eess-py.

## Fix

Not written. Each is a sentence or a table row in the page named; 2 is a correction, with `.py` named among the files
whose waivers are read, by eess-py.

## Verification

- [ ] 1: `docs=` and `imperative=` are in the README's table and `docs/python.md`, with what reads each.
- [ ] 2: `docs/violation-reporting.md` says a waiver in a `.py` file is read by eess-py.
- [ ] 3: the baseline section says what `root` is and which paths the file holds.
- [ ] 4: the README says, beside `--format github`, where to run from for the annotations to land.
- [ ] 5: the install section names `uv add --group`.
- [ ] 6: "What a green rests on" says what a healthy "looked at" is.
- [ ] 7: a brace glob is shown where `do_not_reside_in` is.
- [ ] The docs tests (`packages/ts`, `tests/docs`) are green.

Deferred: none
