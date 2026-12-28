# Bug 1090: six things the Python pages do not say, or say wrongly

## Status

- **State:** Fixed — 2026-12-28, on the branch `fix-eess-py-pages`: each of the six is said in the page it names, as measured on eess-py 1.0.0 as released and on a wheel of the branch. `imperative` is said to be read by nothing in Python, which is [bug 1099](../1099-a-rules-imperative-is-taken-in-python-and-read-by-no-command-of-pythons.md). As recorded: each of the six checked on 2026-12-28 against `packages/py/README.md`, `docs/python.md` and `docs/violation-reporting.md` as they stand on `eess-py-next`, and against eess-py 1.0.0 as released where a behaviour is claimed.
- **Severity:** Low. Documentation: one sentence says the opposite of what eess-py does, five things are not said. No runtime effect.
- **Origin:** inbound · the adoption of eess-py 1.0.0 in a second Python adopter's project, 2026-12-28; each checked here
- **Reported:** 2026-12-28 · **Fixed:** 2026-12-28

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
   [bug 1087](../1087-a-baseline-written-outside-a-git-repository-holds-absolute-paths.md).
4. **`uv add --dev eess-py` is the only form shown** (`packages/py/README.md:36`). A project whose CI installs named
   groups (`uv sync --group test`) wants `uv add --group test eess-py`; `dev` works because uv installs it by default,
   and is left out by `--no-dev` and `--no-default-groups`. One clause.
   ([Bug 1084](./1084-the-readme-does-not-say-that-uv-sync-removes-an-eess-py-installed-with-uv-pip.md) is the README's
   other install gap.)
5. **"The rule that looked at least" reads as a warning where it is the right answer.** `packages/py/README.md:243`
   says "a filter that is too narrow shows here". For a rule about one module, "1 of the 214 Python files read" (the
   adopter's figure) is as it should be, on every run. The page does not say that the line is information, nor when it
   is a red flag: zero, or fewer than the glob should match.
6. **Nothing says that a glob takes alternatives in braces.** `do_not_reside_in("lending/desk.py", "lending/shelf.py")`
   raises Python's own `TypeError` (the filter takes one glob, as every dialect's does), and the adopter chained
   `.and_().do_not_reside_in(…)` three deep. `do_not_reside_in("lending/{desk,shelf}.py")` says it in one step
   (measured: it passes, and goes red on a planted import). No page shows a brace.

Not among them, for it is a behaviour and no sentence: where GitHub's annotations land for a project in a subfolder of
its repository is [bug 1091](../1091-the-github-formats-annotations-name-files-from-the-working-folder.md).

## Reproduction

Read the lines named. For 2: a `.py` file with `# eess-exclude <id>: <reason>` above a finding of the rule `<id>`, and
`eess check`. For 6: the two calls above.

## Root cause

1, 3, 4, 5 and 6 were never written. 2 was true of the kernel's own lexer when it was written and is not true since
a dialect lends the kernel its comments
([ADR-012](../../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md)); the page was not changed with eess-py.

## Fix

Written. Each is a sentence or a table row in the page named; 2 is a correction, with `.py` named among the files
whose waivers are read, by eess-py, and with what the page did not say of any dialect: a waiver left over a line that
has no finding any more is told to nobody and waives the next one
([bug 0836](../0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md)).

## Verification

- [x] 1: `docs=` and `imperative=` are in the README's table and `docs/python.md`, with what reads each. Measured: `docs` is the `Docs:` line of the terminal's report, in GitHub's annotation and in the JSON; `imperative` is in none of the three, and Python's `eess` has no `explain` ([bug 1099](../1099-a-rules-imperative-is-taken-in-python-and-read-by-no-command-of-pythons.md)). `native/ci/docs_python.py` runs a rule with `docs=` and holds the page to its `Docs:` line.
- [x] 2: `docs/violation-reporting.md` says a waiver in a `.py` file is read by eess-py, what it looks like, and that one with no reason fails the rule. Measured: the line and the block form waive and are listed; a waiver with no reason is a finding of its rule, exit 1.
- [x] 3: the baseline section says what `root` is and which paths the file holds. Measured: written from one folder of a repository and read from another, the baseline holds its findings back.
- [x] 4: the install section names `uv add --group`. Measured with uv 0.13.1: a `test` group is installed by `uv sync --group test` and not by `uv sync`; `dev` is left out by `--no-dev` and `--no-default-groups`.
- [x] 5: "What a green rests on" says what a healthy "looked at" is.
- [x] 6: a brace glob is shown where `do_not_reside_in` is, in the README's section 2 and under the page's set of rules. Measured: `do_not_reside_in("app/{db,migrations}.py")` and `reside_in("{app,jobs}/**")` select as written, and a second glob is a `TypeError`.
- [x] The docs tests (`packages/ts`, `tests/docs`) are green.

Deferred: none
