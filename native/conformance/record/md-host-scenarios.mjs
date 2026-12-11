// eess-md's calls whose inputs are the caller's own functions (a `normalize`), and a preset's
// writes on stderr, which no data case of eess's suite carries (findings 4991, 4992, 4993): each
// made here of a built eess-md package, so that stock eess's answer is recorded
// (`record/md-host-cases.mjs`, into `cases/host/eess-md.json`) and the native package's is compared
// with it (`replay/md-host-cases.mjs`). Each scenario is `(pkg) => answer`, `pkg`: `{ md, adr }`;
// what it writes on stderr, what it throws, and the values a caller's function was handed (each
// once, sorted: how often is finding 4762's) are part of the answer. Run in `/` (`answersOf`), and
// with stdout not a terminal (no colour).
import path from 'node:path'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { createHash } from 'node:crypto'
import { pathToFileURL } from 'node:url'

/** `fn()`'s value, what it wrote on stderr (each write), and what it threw, as data. */
function answered(fn, handed = []) {
  const written = []
  const write = process.stderr.write
  process.stderr.write = (chunk) => {
    written.push(String(chunk))
    return true
  }
  let value
  let threw
  try {
    value = fn()
  } catch (error) {
    threw = { name: error?.name, message: error?.message }
  } finally {
    process.stderr.write = write
  }
  return JSON.parse(JSON.stringify({ value, stderrWrites: written, threw, handed: [...new Set(handed.map(String))].sort() }))
}

/** A receipt as data: each finding's element, line, message and kind, and `examined`. */
const receipt = (found) => ({
  findings: found.map((v) => ({ element: v.element, line: v.line ?? null, message: v.message, configuration: v.bypassFilters === true })),
  examined: found.examined ?? null,
})

/** A caller's function that records each value it is handed (after `tag`, when given), then answers `made(value)`. */
const recording = (handed, made, tag = '') => (v) => {
  handed.push(`${tag}${v}`)
  return made(v)
}

const record = (state) => `# R\n\n**State:** ${state}\n`

/**
 * What a function returned as a host hands it to the engine (`host.rs`, an `apply` answer marked
 * `tagged`): `undefined`, a number JSON cannot hold, a bigint, a function or a symbol each tagged.
 */
const tagged = (v) => {
  if (v === undefined) return { $undefined: true }
  if (typeof v === 'number' && !Number.isFinite(v)) return { $number: String(v) }
  if (typeof v === 'bigint') return { $bigint: String(v) }
  if (typeof v === 'function' || typeof v === 'symbol') return { $opaque: typeof v }
  return v
}

/** A caller's function as a plan names it to the engine: the host's function `id`. */
const fn = (id) => ({ host: id, as: 'function', description: '', source: null })
/** A pattern as a plan writes it. */
const pattern = (re) => ({ regex: re.source, flags: re.flags })

/**
 * A rule over a text corpus whose caller's functions each answer `made[i]`, judged, with its input
 * as data (`input`: the corpus's root and texts, the rule's chain as the engine reads it, each
 * function named `fn(i)`, and what function `i` answered for each value it was handed, as a host
 * hands it), so a native runner can judge it again with a host of its own (`host_cases.rs`).
 * `rule(c, functions)` makes the rule of the corpus and the recording functions.
 */
function hostRule(md, files, made, chain, rule) {
  const handed = []
  const each = made.map(() => [])
  const functions = made.map((m, i) => (v) => {
    handed.push(v)
    each[i].push(v)
    return m(v)
  })
  const c = md.corpusFromText(files)
  const answer = answered(() => receipt(rule(c, functions).violations()), handed)
  const answers = each.map((vs, i) => Object.fromEntries(vs.map((v) => [v, tagged(made[i](v))])))
  return { input: { root: c.root, files, chain, answers }, ...answer }
}

const PATH = /(?:^|\/)(?<value>[^/-]+)-[^/]*\.md$/
const TITLE = /^Note (?<value>\S+):/

/** `agreeWithPath` over documents whose path and title each read a value, `normalize` answering `made`. */
const pathAgreement = (md, files, made) =>
  hostRule(
    md,
    files,
    [made],
    [{ name: 'docs', args: [{ corpus: 'c' }] }, { name: 'should', args: [] }, { name: 'agreeWithPath', args: [{ path: pattern(PATH), title: pattern(TITLE), normalize: fn(0) }] }],
    (c, [normalize]) => md.docs(c).should().agreeWithPath({ path: PATH, title: TITLE, normalize }),
  )

/** `agreeWithFolder` over the State field, `normalize` answering `made`. */
const folderAgreement = (md, files, groups, made) =>
  hostRule(
    md,
    files,
    [made],
    [{ name: 'docs', args: [{ corpus: 'c' }] }, { name: 'should', args: [] }, { name: 'agreeWithFolder', args: [{ field: { label: 'State', forms: ['bold'] }, groups, direction: 'both', normalize: fn(0) }] }],
    (c, [normalize]) => md.docs(c).should().agreeWithFolder({ field: { label: 'State', forms: ['bold'] }, groups, direction: 'both', normalize }),
  )

/** `n/<path>-a.md` titled `Note <title>: a`, for each pair. */
const notes = (pairs) => Object.fromEntries(pairs.map(([p, t], i) => [`n${String(i)}/${p}-a.md`, `# Note ${t}: a\n`]))

/** An ADR folder: one ADR whose enforcement table has a tier the preset refuses. */
const ADRS = {
  'docs/adr/001-a.md': '# ADR 001: a\n\n## Enforcement\n\n| Clause | Tier | Mechanism | Status |\n| --- | --- | --- | --- |\n| one | 9 | a gate | live |\n',
  'docs/adr/002-b.md': '# ADR 002: b\n\nNo table.\n',
}

/**
 * `adrEnforcement(corpusFromText(ADRS), options)`, with its input as data (`input`: the corpus's
 * root and texts, and the options), so a native runner can make the call again without a host
 * (`crates/eess-md-native/tests/host_cases.rs`).
 */
function adrCall(md, adr, options) {
  const c = md.corpusFromText(ADRS)
  return { input: { preset: 'adrEnforcement', root: c.root, files: ADRS, options }, ...answered(() => receipt(adr.adrEnforcement(c, options))) }
}

/**
 * What a corpus constructor made (finding 5302): its root, its index and its documents with their
 * frozen flags, or what it threw (its name, subject, message and `String(error)`, byte for byte).
 * `tmp`, a folder written `<TMP>`.
 */
function loadedCorpus(make, tmp = '') {
  let value
  let threw
  try {
    const c = make()
    value = { root: c.root, fileIndex: [...c.fileIndex], documents: c.documents().map((d) => [d.relPath, d.frozen, d.file]) }
  } catch (error) {
    threw = { name: error?.name, subject: error?.subject, message: error?.message, string: String(error) }
  }
  const answer = JSON.parse(JSON.stringify({ value, threw }))
  return tmp === '' ? answer : JSON.parse(JSON.stringify(answer).replaceAll(tmp, '<TMP>'))
}

/**
 * A folder on disk for `corpus()` (finding 5302): documents in roots, frozen folders and an ignored
 * one, a lane holding no record, a file that is not Markdown, and one under a folder never walked.
 */
const DISK = {
  'README.md': '# R\n',
  'docs/a.md': '# A\n',
  'docs/b.md': '# B\n',
  'docs/completed/c.md': '# C\n',
  'docs/archived/d.md': '# D\n',
  'docs/wont-do/e.md': '# E\n',
  'site/x.md': '# X\n',
  'src/x.ts': 'export const x = 1\n',
  'lane/.gitkeep': '',
  'notes/n.txt': 'n\n',
  'node_modules/p/r.md': '# P\n',
}

/** `corpus({ cwd, ...options })` over {@link DISK} written to a fresh folder. */
function diskCorpus(md, options) {
  const tmp = mkdtempSync(path.join(tmpdir(), 'md-host-corpus-'))
  try {
    for (const [rel, text] of Object.entries(DISK)) {
      mkdirSync(path.dirname(path.join(tmp, rel)), { recursive: true })
      writeFileSync(path.join(tmp, rel), text)
    }
    return loadedCorpus(() => md.corpus({ cwd: tmp, ...options }), tmp)
  } finally {
    rmSync(tmp, { recursive: true, force: true })
  }
}

const TEXTS = { 'docs/a.md': '# A\n', 'docs/archived/b.md': '# B\n', 'docs/c.ts': 'x\n', 'notes/n.md': '# N\n', 'z.md': '# Z\n' }

/** Texts under two folders and beside them, for roots that span segments (finding 5595). */
const SPANS = {
  'a/b/x.md': '# X\n\n[y](../../c/y.md), [z](../../z.md) and [gone](../gone.md)\n',
  'a/y.md': '# AY\n',
  'c/y.md': '# Y\n',
  'c/.h.md': '# H\n',
  'docs/a.md': '# A\n',
  'docs/sub/b.md': '# B\n',
  'docs/.h.md': '# H\n',
  'z.md': '# Z\n',
}

/**
 * The globs the kernel's reader refused at load (finding 5595), which picomatch reads: an extglob
 * across segments in roots, ignore and frozen, an extglob left open, a brace option of stars alone
 * after a globstar, a run of backslashes, a class left open; and rules over such a corpus, the links
 * rule reading its roots (`outside-roots`).
 */
const globScenarios = {
  'corpusFromText-extglob-across-segments-root': ({ md }) => loadedCorpus(() => md.corpusFromText(SPANS, { roots: ['@(a/b|c)/*.md'] })),
  'corpusFromText-extglob-across-segments-frozen-and-ignore': ({ md }) =>
    loadedCorpus(() => md.corpusFromText(SPANS, { roots: ['**/*.md'], frozen: ['@(docs/sub|c)/**'], ignore: ['+(a/b|z).md', '!(**/*.md)'] })),
  'corpusFromText-negated-extglob-across-segments-root': ({ md }) => loadedCorpus(() => md.corpusFromText(SPANS, { roots: ['!(**/y.md)'] })),
  'corpusFromText-open-extglob-root-is-dead': ({ md }) => loadedCorpus(() => md.corpusFromText(SPANS, { roots: ['docs/**', '@(a|b'] })),
  'corpusFromText-brace-stars-after-globstar-root': ({ md }) => loadedCorpus(() => md.corpusFromText(SPANS, { roots: ['docs/**/{*,x}.md'] })),
  'corpusFromText-backslash-run-and-open-class-ignore': ({ md }) =>
    loadedCorpus(() => md.corpusFromText(SPANS, { roots: ['docs/**'], ignore: ['docs/x\\\\\\', 'docs/[ab', 'docs/sub/[b.md'] })),
  'corpus-extglob-across-segments-root': ({ md }) => diskCorpus(md, { roots: ['@(docs/completed|site)/*.md', 'README.md'], ignore: ['+(docs/archived|x)/**'], frozen: ['?(docs/)completed/**'] }),
  'links-over-an-extglob-across-segments-root': ({ md }) => answered(() => receipt(md.links(md.corpusFromText(SPANS, { roots: ['@(a/b|c)/*.md'] })).should().resolve().violations())),
  'vocabulary-fromFolders-extglob-across-segments': ({ md }) => {
    const c = md.corpusFromText({ 'a.md': '# A\n\n**State:** Open\n', 'docs/open/b.md': '# B\n', 'docs/x/y/c.md': '# C\n' })
    return answered(() => receipt(md.fields(c, { label: 'State', forms: ['bold'] }).should().resolveAgainst(md.vocabulary(c, { fromFolders: 'docs/!(**/x)' })).violations()))
  },
  'docs-over-an-extglob-across-segments-root': ({ md }) => answered(() => receipt(md.docs(md.corpusFromText(SPANS, { roots: ['@(a/b|c)/*.md'] })).should().haveSection('X').violations())),
  ...negatedScenarios(),
}

/**
 * A glob with a leading `!` (an odd run of them), which picomatch negates (finding 5627), at every
 * place eess-md hands a caller's glob to picomatch: the loader's `roots`, `ignore` and `frozen` and
 * its dead-root, `expectEmptyRoots` and frozen checks, a rule's `resideInFolder` and
 * `resideInFile` with their selector diagnosis, `vocabulary`'s `fromFolders` and `fromHeadings`,
 * `agreeWithFolder`'s folders, and the links rule reading the corpus's roots.
 */
function negatedScenarios() {
  const fields = { 'a/one.md': '# One\n\n**State:** Open\n', 'docs/two.md': '# Two\n\n**State:** b\n', 'docs/b/three.md': '# Three\n\n**State:** Fixed\n' }
  const vocab = (md, options) => {
    const c = md.corpusFromText(fields)
    return answered(() => receipt(md.fields(c, { label: 'State', forms: ['bold'] }).should().resolveAgainst(md.vocabulary(c, options)).violations()))
  }
  return {
    'corpusFromText-negated-root': ({ md }) => loadedCorpus(() => md.corpusFromText(SPANS, { roots: ['!docs/**'] })),
    'corpusFromText-negated-root-beside-another': ({ md }) => loadedCorpus(() => md.corpusFromText(SPANS, { roots: ['z.md', '!a/**'] })),
    'corpusFromText-doubly-negated-root': ({ md }) => loadedCorpus(() => md.corpusFromText(SPANS, { roots: ['!!docs/**', '!!!c/**'] })),
    'corpusFromText-negated-ignore': ({ md }) => loadedCorpus(() => md.corpusFromText(SPANS, { roots: ['**/*.md'], ignore: ['!docs/**'] })),
    'corpusFromText-negated-frozen': ({ md }) => loadedCorpus(() => md.corpusFromText(SPANS, { frozen: ['!docs/**'] })),
    'corpusFromText-negated-frozen-marks-none': ({ md }) => loadedCorpus(() => md.corpusFromText(SPANS, { roots: ['docs/**'], frozen: ['!docs/**'] })),
    'corpusFromText-negated-root-only-ignored': ({ md }) => loadedCorpus(() => md.corpusFromText(SPANS, { roots: ['docs/**', '!docs/**'], ignore: ['!docs/**'] })),
    'corpusFromText-negated-root-declared-empty': ({ md }) => loadedCorpus(() => md.corpusFromText(SPANS, { roots: ['docs/**', '!**'], expectEmptyRoots: ['!**'] })),
    'corpusFromText-negated-frozen-declared-empty': ({ md }) => loadedCorpus(() => md.corpusFromText(SPANS, { roots: ['docs/**'], frozen: ['!**'], expectEmptyFrozen: ['!**'] })),
    'corpus-negated-root-ignore-frozen': ({ md }) => diskCorpus(md, { roots: ['!docs/**'], ignore: ['!site/**', 'README.md'], frozen: ['!site/x/**'] }),
    'links-over-a-negated-root': ({ md }) => answered(() => receipt(md.links(md.corpusFromText(SPANS, { roots: ['!c/**', '!a/**'] })).should().resolve().violations())),
    'docs-that-reside-in-a-negated-folder': ({ md }) =>
      answered(() => receipt(md.docs(md.corpusFromText(SPANS, { roots: ['**/*.md'] })).that().resideInFolder('!docs/**').should().haveSection('X').violations())),
    'docs-that-reside-in-a-negated-file-unloaded': ({ md }) =>
      answered(() => receipt(md.docs(md.corpusFromText(SPANS, { roots: ['docs/**'] })).that().resideInFile('!docs/**').should().notExist().violations())),
    'vocabulary-fromFolders-negated': ({ md }) => vocab(md, { fromFolders: '!docs' }),
    'vocabulary-fromHeadings-negated': ({ md }) => vocab(md, { fromHeadings: { files: '!docs/**' } }),
    'agreeWithFolder-negated-folders': ({ md }) =>
      answered(() =>
        receipt(
          md
            .docs(md.corpusFromText(fields))
            .should()
            .agreeWithFolder({ field: { label: 'State', forms: ['bold'] }, direction: 'both', groups: [{ values: ['Open', 'b'], folders: ['!docs/b/**'] }, { values: ['Fixed'], folders: ['!a/**', '!!x/**'] }] })
            .violations(),
        ),
      ),
  }
}

/** A text corpus with a root of its own (finding 5596), and the rules over it: one root per map of texts. */
const OWN_ROOT = '/eess-md-host-scenario-5596'
const POINTING = (above) => `# A\n\n${above}\nSee \`src/missing.ts:1\` and [b](b.md) and [gone](gone.md).\n`
const ownRootScenarios = {
  'corpusFromText-own-root-docs-rule': ({ md }) => answered(() => receipt(md.docs(md.corpusFromText({ 'a.md': '# A\n' }, { root: `${OWN_ROOT}/docs` })).should().haveSection('X').violations())),
  'corpusFromText-own-root-links-rule': ({ md }) =>
    answered(() => receipt(md.links(md.corpusFromText({ 'docs/a.md': POINTING('Plain.'), 'docs/b.md': '# B\n' }, { root: `${OWN_ROOT}/links` })).should().resolve().violations())),
  'corpusFromText-own-root-pointers-rule': ({ md }) =>
    answered(() => receipt(md.pointers(md.corpusFromText({ 'docs/a.md': POINTING('Plain.') }, { root: `${OWN_ROOT}/pointers` })).that().areLive().should().resolve().rule({ id: 'demo/pointers' }).violations())),
  'corpusFromText-own-root-pointers-waived': ({ md }) =>
    answered(() =>
      receipt(
        md
          .pointers(md.corpusFromText({ 'docs/a.md': POINTING('<!-- eess-exclude demo/pointers: lands later -->') }, { root: `${OWN_ROOT}/waived` }))
          .that()
          .areLive()
          .should()
          .resolve()
          .rule({ id: 'demo/pointers' })
          .violations(),
      ),
    ),
  'corpusFromText-own-root-pointers-external-roots': ({ md }) =>
    answered(() => receipt(md.pointers(md.corpusFromText({ 'docs/a.md': POINTING('Plain.') }, { root: `${OWN_ROOT}/external` })).should().resolve({ externalRoots: ['/tmp'] }).violations())),
}

/** The loader's choices and refusals (finding 5302): each a call of `corpus()` or `corpusFromText()`. */
const corpusScenarios = {
  'corpus-loads-roots-frozen-by-default': ({ md }) => diskCorpus(md, { roots: ['docs/**'] }),
  'corpus-loads-roots-and-ignore': ({ md }) => diskCorpus(md, { roots: ['docs/**', '**/*.md'], ignore: ['site/**', 'docs/b.md'], frozen: ['**/wont-do/**', 'docs/archived/**'] }),
  'corpus-root-matching-only-code-is-not-refused': ({ md }) => diskCorpus(md, { roots: ['src/**', 'docs/*.md'] }),
  'corpus-every-root-dead-loads-nothing': ({ md }) => diskCorpus(md, { roots: ['nope/**', 'none/**'] }),
  'corpus-dead-root': ({ md }) => diskCorpus(md, { roots: ['docs/**', 'dcos/**'] }),
  'corpus-dead-roots': ({ md }) => diskCorpus(md, { roots: ['docs/**', 'a-typo/**', 'b-typo/**'] }),
  'corpus-root-matching-only-ignored-files': ({ md }) => diskCorpus(md, { roots: ['docs/**', 'site/**'], ignore: ['site/**'] }),
  'corpus-expect-empty-root-not-a-root': ({ md }) => diskCorpus(md, { roots: ['docs/**'], expectEmptyRoots: ['lane/**'] }),
  'corpus-expect-empty-root-that-loads': ({ md }) => diskCorpus(md, { roots: ['docs/**', 'site/**'], expectEmptyRoots: ['site/**', 'site/**'] }),
  'corpus-expect-empty-root-empty-lane': ({ md }) => diskCorpus(md, { roots: ['docs/**', 'lane/**'], expectEmptyRoots: ['lane/**'] }),
  'corpus-expect-empty-root-dead-beside-it': ({ md }) => diskCorpus(md, { roots: ['docs/**', 'lane/**', 'dcos/**'], expectEmptyRoots: ['lane/**'] }),
  'corpus-frozen-marks-none': ({ md }) => diskCorpus(md, { roots: ['docs/**'], frozen: ['**/archived/**', 'archve/**'] }),
  'corpus-frozen-text-faults': ({ md }) => diskCorpus(md, { roots: ['docs/**'], frozen: ['/docs/archived/**', '../docs/**', 'docs/./completed/**', './docs/archived/**'] }),
  'corpus-frozen-with-nothing-loaded': ({ md }) => diskCorpus(md, { roots: ['nope/**'], frozen: ['typo/**'] }),
  'corpus-expect-empty-frozen-not-a-glob': ({ md }) => diskCorpus(md, { roots: ['docs/**'], expectEmptyFrozen: ['**/wont-do/**'] }),
  'corpus-expect-empty-frozen-that-marks': ({ md }) => diskCorpus(md, { roots: ['docs/**'], frozen: ['**/wont-do/**', '**/later/**'], expectEmptyFrozen: ['**/wont-do/**', '**/later/**'] }),
  'corpus-roots-and-frozen-faults-in-order': ({ md }) => diskCorpus(md, { roots: ['docs/**', 'dcos/**'], frozen: ['typo/**'], expectEmptyRoots: ['x/**'] }),
  'corpus-with-no-options': ({ md }) => loadedCorpus(() => md.corpus()),
  'corpusFromText-loads-by-default': ({ md }) => loadedCorpus(() => md.corpusFromText(TEXTS)),
  'corpusFromText-loads-roots-ignore-frozen': ({ md }) => loadedCorpus(() => md.corpusFromText(TEXTS, { roots: ['**/*.md'], ignore: ['notes/**'], frozen: ['docs/archived/**'] })),
  'corpusFromText-own-root': ({ md }) => loadedCorpus(() => md.corpusFromText({ 'a.md': '# A\n' }, { root: '/eess-md-host-scenario-5302' })),
  'corpusFromText-dead-root': ({ md }) => loadedCorpus(() => md.corpusFromText(TEXTS, { roots: ['docs/**', 'dcos/**'] })),
  'corpusFromText-frozen-marks-none': ({ md }) => loadedCorpus(() => md.corpusFromText(TEXTS, { frozen: ['wont-do/**'] })),
  'corpusFromText-reserved-root': ({ md }) => loadedCorpus(() => md.corpusFromText(TEXTS, { root: '/__eess_text_corpus__/mine' })),
  'corpusFromText-root-above-reserved': ({ md }) => loadedCorpus(() => md.corpusFromText(TEXTS, { root: '/' })),
  ...Object.fromEntries(
    [
      ['empty', ''],
      ['backslash', 'a\\b.md'],
      ['absolute', '/abs.md'],
      ['drive', 'C:/abs.md'],
      ['parent', 'docs/../x.md'],
      ['dot-start', './x.md'],
      ['double-slash', 'a//b.md'],
      ['dot-segment', 'a/./b.md'],
      ['trailing-slash', 'a/'],
      ['ignored-folder', 'docs/dist/x.md'],
    ].map(([name, key]) => [`corpusFromText-key-${name}`, ({ md }) => loadedCorpus(() => md.corpusFromText({ 'docs/a.md': '# A\n', [key]: '# K\n' }))]),
  ),
  'corpusFromText-key-letter-case': ({ md }) => loadedCorpus(() => md.corpusFromText({ 'docs/a.md': '# A\n', 'Docs/b.md': '# B\n' })),
  'corpusFromText-key-file-and-folder': ({ md }) => loadedCorpus(() => md.corpusFromText({ 'docs/a.md': '# A\n', docs: 'x' })),
  ...globScenarios,
  ...ownRootScenarios,
}

/**
 * A hand-written predicate whose `test` (or `undecided`) answers a value that is not a boolean
 * (finding 5665): stock reads it by its truthiness where a selection is two-valued (no predicate has
 * `undecided`, `partition`'s `every`, `not`'s `!`), and spreads it into the causes where it is
 * three-valued (`membership`'s `causes.push(...m)`, which throws on a value that is not iterable).
 * Each value in each context: a links rule (two-valued, and three-valued beside a predicate whose
 * `undecided` answers `[]`), a docs rule, an `inDocuments` lift, `and()`/`or()`/`not()`, and the
 * `select()` door.
 */
const VALUES = {
  ab: 'ab',
  empty: '',
  zero: 0,
  nan: Number.NaN,
  null: null,
  undefined,
  object: {},
  true: true,
  false: false,
  'numbers-and-text': [1, 'x'],
  'empty-array': [],
  cause: [{ file: 'docs/a.md', line: 3, element: 'e', message: 'm' }],
  'cause-of-other-members': [{ file: 'docs/a.md', line: 'two', element: 7, message: undefined }],
  'cause-without-element-or-message': [{ file: 'docs/a.md', line: 3 }],
  'null-cause': [null],
  'undefined-cause': [undefined],
  set: new Set(['s']),
  // Finding 5711: where a `null` or `undefined` cause stands among others.
  'cause-then-null': [{ file: 'docs/a.md', line: 3, element: 'e', message: 'm' }, null],
  'undefined-then-cause': [undefined, { file: 'docs/a.md', line: 3, element: 'e', message: 'm' }],
  'cause-of-a-boolean-and-null': [{ file: 'docs/a.md', line: 3, element: true, message: null }],
}
const LINKS = { 'docs/a.md': '# A\n\nSee [b](b.md) and [x](missing.md).\n', 'docs/b.md': '# B\n' }
/** A predicate that can be undecided and never is: the selection beside it is three-valued. */
const ABLE = { description: 'able', test: () => true, undecided: () => [] }
const valued = (value) => ({ description: 'valued', test: () => value })
function valueScenarios() {
  const out = {}
  for (const [name, value] of Object.entries(VALUES)) {
    out[`predicate-test-${name}-two-valued`] = ({ md }) => answered(() => receipt(md.links(md.corpusFromText(LINKS)).that().satisfy(valued(value)).should().resolve().violations()))
    out[`predicate-test-${name}-three-valued`] = ({ md }) =>
      answered(() => receipt(md.links(md.corpusFromText(LINKS)).that().satisfy(valued(value)).satisfy(ABLE).should().resolve().violations()))
    out[`predicate-test-${name}-docs-three-valued`] = ({ md }) =>
      answered(() => receipt(md.docs(md.corpusFromText(LINKS)).that().satisfy(ABLE).satisfy(valued(value)).should().haveSection('Z').violations()))
    out[`predicate-test-${name}-in-documents`] = ({ md }) => answered(() => receipt(md.links(md.corpusFromText(LINKS)).that().satisfy(md.inDocuments(valued(value))).should().resolve().violations()))
    out[`predicate-undecided-${name}`] = ({ md }) =>
      answered(() => receipt(md.links(md.corpusFromText(LINKS)).that().satisfy({ description: 'undecided', test: () => true, undecided: () => value }).should().resolve().violations()))
  }
  for (const name of ['ab', 'empty', 'zero', 'cause']) {
    const value = VALUES[name]
    out[`predicate-test-${name}-and-two-valued`] = ({ md }) =>
      answered(() => receipt(md.docs(md.corpusFromText(LINKS)).that().satisfy(md.and(valued(value), { description: 'yes', test: () => true })).should().haveSection('Z').violations()))
    out[`predicate-test-${name}-and-three-valued`] = ({ md }) =>
      answered(() => receipt(md.docs(md.corpusFromText(LINKS)).that().satisfy(md.and(valued(value), ABLE)).should().haveSection('Z').violations()))
    out[`predicate-test-${name}-or-three-valued`] = ({ md }) =>
      answered(() => receipt(md.docs(md.corpusFromText(LINKS)).that().satisfy(md.or({ description: 'no', test: () => false }, valued(value), ABLE)).should().haveSection('Z').violations()))
    out[`predicate-test-${name}-not-three-valued`] = ({ md }) =>
      answered(() => receipt(md.docs(md.corpusFromText(LINKS)).that().satisfy(md.not(valued(value))).satisfy(ABLE).should().haveSection('Z').violations()))
    out[`predicate-test-${name}-docs-select`] = ({ md }) => answered(() => md.docs(md.corpusFromText(LINKS)).that().satisfy(valued(value)).satisfy(ABLE).select().map((d) => d.relPath))
  }
  Object.assign(out, kindScenarios(), whenScenarios(), nameScenarios())
  return out
}

/**
 * Finding 5975: a value the caller hands a combinator that is not a predicate, or one whose `test`
 * or `undecided` is not a function, asked by the combination's own `test()` and `undecided()`, by
 * core's `partition` and `membership`, and by a builder's selection. What JavaScript throws names
 * the call as stock's code is written at that place: `combine`'s `p.test(element)`, `not()`'s
 * `input.test(element)`, `negatedTest`'s and `not()`'s `input.undecided?.(element)`, `judge`'s
 * `predicate.undecided?.(element)` and `predicate.test(element)`, `partition`'s `p.test(e)`. (A
 * matcher is a function by the time it is called, so no matcher's call is named in a throw.)
 */
const NOT_PREDICATES = {
  'no-test': () => ({ description: 'no test' }),
  'test-number': () => ({ description: 'test 5', test: 5 }),
  'test-null': () => ({ description: 'test null', test: null }),
  number: () => 5,
  text: () => 'x',
  null: () => null,
  undefined: () => undefined,
  'undecided-text': () => ({ description: 'undecided text', test: () => true, undecided: 'x' }),
  'undecided-zero': () => ({ description: 'undecided zero', test: () => true, undecided: 0 }),
  'undecided-without-test': () => ({ description: 'undecided without test', undecided: () => [] }),
}
function nameScenarios() {
  const E = 'e'
  const YES = { description: 'yes', test: () => true }
  const NO = { description: 'no', test: () => false }
  const undecidedOf = (p) => (p.undecided === undefined ? 'no undecided' : p.undecided(E))
  const FORMS = {
    'and-test': ({ md }, x) => md.and(x, YES).test(E),
    'or-test': ({ md }, x) => md.or(NO, x).test(E),
    'not-test': ({ md }, x) => md.not(x).test(E),
    'and-three-valued-test': ({ md }, x) => md.and(x, ABLE).test(E),
    'and-three-valued-undecided': ({ md }, x) => undecidedOf(md.and(x, ABLE)),
    'or-three-valued-test': ({ md }, x) => md.or(NO, x, ABLE).test(E),
    'not-undecided': ({ md }, x) => undecidedOf(md.not(x)),
    'and-of-not-three-valued-test': ({ md }, x) => md.and(md.not(x), ABLE).test(E),
    'partition-two-valued': ({ coreInternal }, x) => coreInternal.partition([E], [x]),
    'partition-three-valued': ({ coreInternal }, x) => coreInternal.partition([E], [x, ABLE]),
    'membership-any': ({ coreInternal }, x) => coreInternal.membership([NO, x], 'any', E),
    'links-selection': ({ md }, x) => receipt(md.links(md.corpusFromText(LINKS)).that().satisfy(x).should().resolve().violations()),
    'docs-selection-three-valued': ({ md }, x) => receipt(md.docs(md.corpusFromText(LINKS)).that().satisfy(ABLE).satisfy(x).should().haveSection('Z').violations()),
  }
  const out = {}
  for (const [value, made] of Object.entries(NOT_PREDICATES)) {
    for (const [form, ask] of Object.entries(FORMS)) out[`combinator-name-${value}-${form}`] = (pkg) => answered(() => ask(pkg, made()))
  }
  return out
}

/**
 * Finding 5714: a predicate whose `undecided` is present but not a function. `partition` and the
 * combinators read it by its truthiness, `inDocuments` by `p.undecided === undefined`, and `judge`
 * calls `predicate.undecided?.(element)`, which throws for a value that is not `null`, `undefined`
 * or a function; `not()`'s `undecided` calls `input.undecided?.(element)`.
 */
const KINDS = { true: true, false: false, null: null, text: 'x', zero: 0, undefined }
function kindScenarios() {
  const out = {}
  for (const [name, u] of Object.entries(KINDS)) {
    const kind = () => ({ description: 'kind', test: () => true, undecided: u })
    out[`predicate-undecided-kind-${name}-two-valued`] = ({ md }) => answered(() => receipt(md.links(md.corpusFromText(LINKS)).that().satisfy(kind()).should().resolve().violations()))
    out[`predicate-undecided-kind-${name}-three-valued`] = ({ md }) =>
      answered(() => receipt(md.links(md.corpusFromText(LINKS)).that().satisfy(kind()).satisfy(ABLE).should().resolve().violations()))
    out[`predicate-undecided-kind-${name}-in-documents`] = ({ md }) => answered(() => receipt(md.links(md.corpusFromText(LINKS)).that().satisfy(md.inDocuments(kind())).should().resolve().violations()))
    out[`predicate-undecided-kind-${name}-not-three-valued`] = ({ md }) =>
      answered(() => receipt(md.docs(md.corpusFromText(LINKS)).that().satisfy(md.not(kind())).satisfy(ABLE).should().haveSection('Z').violations()))
    out[`predicate-undecided-kind-${name}-and`] = ({ md }) => answered(() => receipt(md.docs(md.corpusFromText(LINKS)).that().satisfy(md.and(kind(), ABLE)).should().haveSection('Z').violations()))
    // `inDocuments(p)` has `undecided` where `p.undecided !== undefined`: its `test()` value spread into findings, or refused.
    out[`predicate-undecided-kind-${name}-in-documents-valued`] = ({ md }) =>
      answered(() => receipt(md.links(md.corpusFromText(LINKS)).that().satisfy(md.inDocuments({ description: 'kind', test: () => [{ file: 'docs/a.md', line: 3, element: 'e', message: 'm' }], undecided: u })).should().resolve().violations()))
  }
  return out
}

/**
 * Finding 5713: stock spreads a value `test()` answered only where `membership` reads it, when it
 * reads it: a value whose iteration runs the caller's code is iterated only three-valued, and a
 * spread that throws on the first element throws before the caller's function is asked of the next.
 */
function whenScenarios() {
  const cause = { file: 'docs/a.md', line: 3, element: 'e', message: 'm' }
  const iterating = (handed) => ({
    *[Symbol.iterator]() {
      handed.push(`iterated ${String(handed.length)}`)
      yield cause
    },
  })
  const out = {}
  for (const [name, three] of [['two-valued', false], ['three-valued', true]]) {
    out[`predicate-test-iterable-${name}`] = ({ md }) => {
      const handed = []
      return answered(() => {
        let b = md.links(md.corpusFromText(LINKS)).that().satisfy({ description: 'iterable', test: () => iterating(handed) })
        if (three) b = b.satisfy(ABLE)
        return receipt(b.should().resolve().violations())
      }, handed)
    }
    out[`predicate-test-spread-throws-before-a-later-throw-${name}`] = ({ md }) => {
      let calls = 0
      const p = {
        description: 'first zero, then throws',
        test: () => {
          calls += 1
          if (calls > 1) throw new Error(`the caller's own error, call ${String(calls)}`)
          return 0
        },
      }
      return answered(() => {
        let b = md.links(md.corpusFromText(LINKS)).that().satisfy(p)
        if (three) b = b.satisfy(ABLE)
        return receipt(b.should().resolve().violations())
      })
    }
  }
  out['predicate-test-iterable-not-three-valued'] = ({ md }) => {
    const handed = []
    return answered(() => receipt(md.docs(md.corpusFromText(LINKS)).that().satisfy(md.not({ description: 'iterable', test: () => iterating(handed) })).satisfy(ABLE).should().haveSection('Z').violations()), handed)
  }
  return out
}

/**
 * Findings 5735 to 5738 and 5474: a hand-written predicate's cause whose members are of any kind,
 * as each reader of stock reads it, and the finding eess-md's builder makes of a rule that asserts
 * nothing. Each member shown as stock's readers write it: its `typeof`, its template literal
 * (`${v}`, which throws on a symbol), its `JSON.stringify` (which leaves out `undefined`, a function
 * and a symbol, and throws on a bigint), and whether it is the caller's own object.
 */
const CAUSE = { file: 'docs/a.md', line: 3, element: 'e', message: 'm' }
const MEMBER_CAUSES = {
  'line-text': { ...CAUSE, line: 'two' },
  'line-undefined': { file: 'docs/a.md', element: 'e', message: 'm' },
  'of-other-members': { file: 'docs/a.md', line: 'two', element: 7, message: undefined },
  'message-null': { ...CAUSE, message: null },
  'element-object': { ...CAUSE, element: { a: 1 } },
  'element-array': { ...CAUSE, element: ['x', 'y'] },
  'message-to-string': { ...CAUSE, message: { toString: () => 'said' } },
  'element-function': { ...CAUSE, element: function named() { return 1 } },
  'element-symbol': { ...CAUSE, element: Symbol('s') },
  'line-symbol': { ...CAUSE, line: Symbol('s') },
  'line-object': { ...CAUSE, line: { n: 2 } },
  'file-number': { ...CAUSE, file: 7 },
  'file-object': { ...CAUSE, file: { f: 1 } },
  'element-bigint': { ...CAUSE, element: 5n },
}
/** A value as stock's readers write it. */
function shown(v, own) {
  const tried = (f) => {
    try {
      return f()
    } catch (error) {
      return { threw: { name: error?.name, message: error?.message } }
    }
  }
  const held = v !== null && (typeof v === 'object' || typeof v === 'function' || typeof v === 'symbol')
  return { type: typeof v, text: tried(() => `${v}`), json: tried(() => JSON.stringify(v) ?? null), ...(held ? { own: v === own } : {}) }
}
/** A finding as data: its keys in order, and each member as stock's readers write it. */
const members = (found, cause = {}) =>
  [...found].map((v) => ({
    keys: Object.keys(v),
    ...Object.fromEntries(['element', 'file', 'line', 'message'].map((k) => [k, shown(v[k], cause[k])])),
    configuration: v.bypassFilters === true,
  }))
/** `answered`, with what it wrote on stdout too (a report in JSON or GitHub's form), as data. */
function answeredOut(fn) {
  const out = []
  const write = process.stdout.write
  process.stdout.write = (chunk) => {
    out.push(String(chunk))
    return true
  }
  try {
    return { ...answered(fn), stdoutWrites: out }
  } finally {
    process.stdout.write = write
  }
}
/** A links rule over `LINKS` whose `test` answers `[cause]`, three-valued beside `ABLE`. */
const causing = (md, cause) => md.links(md.corpusFromText(LINKS)).that().satisfy(valued([cause])).satisfy(ABLE)
function causeScenarios() {
  const out = {}
  for (const [name, cause] of Object.entries(MEMBER_CAUSES)) {
    const at = `predicate-cause-${name}`
    out[`${at}-violations`] = ({ md }) => answeredOut(() => members(causing(md, cause).should().resolve().violations(), cause))
    out[`${at}-check`] = ({ md }) => answeredOut(() => causing(md, cause).should().resolve().check())
    out[`${at}-check-json`] = ({ md }) => answeredOut(() => causing(md, cause).should().resolve().check({ format: 'json' }))
    out[`${at}-check-github`] = ({ md }) => answeredOut(() => causing(md, cause).should().resolve().check({ format: 'github' }))
    out[`${at}-warn`] = ({ md }) => answeredOut(() => causing(md, cause).should().resolve().warn())
    out[`${at}-docs-select`] = ({ md }) => answeredOut(() => md.docs(md.corpusFromText(LINKS)).that().satisfy(valued([cause])).satisfy(ABLE).select().map((d) => d.relPath))
    out[`${at}-in-documents`] = ({ md }) => answeredOut(() => members(md.links(md.corpusFromText(LINKS)).that().satisfy(md.inDocuments(valued([cause]))).should().resolve().violations(), cause))
  }
  // Finding 5736: `select()`'s door reads only the first cause (`const [first] = undecided`).
  for (const name of ['null-cause', 'undefined-cause', 'undefined-then-cause', 'cause-then-null']) {
    const value = VALUES[name]
    out[`predicate-test-${name}-docs-select`] = ({ md }) => answered(() => md.docs(md.corpusFromText(LINKS)).that().satisfy(valued(value)).satisfy(ABLE).select().map((d) => d.relPath))
    out[`predicate-test-${name}-links-select`] = ({ md }) =>
      answered(() => md.links(md.corpusFromText(LINKS)).that().satisfy(valued(value)).satisfy(ABLE).select().map((l) => `${l.doc.relPath}:${String(l.line)}`))
    out[`predicate-test-${name}-boxes-select`] = ({ md }) =>
      answered(() => md.taskItems(md.corpusFromText(BOXES)).that().satisfy(valued(value)).satisfy(ABLE).select({ label: 'box', identify: (t) => ({ name: String(t.line) }) }).elements.map((t) => t.line))
  }
  // Finding 5738: an unread box is read by `membership` (`box-mark-findings.ts`' `inScope`), which
  // spreads a value that is not a boolean, whatever the selection's own reading.
  for (const name of ['ab', 'empty', 'zero', 'cause']) {
    const value = VALUES[name]
    out[`predicate-test-${name}-unread-box-two-valued`] = ({ md }) => answered(() => receipt(md.taskItems(md.corpusFromText(BOXES)).that().satisfy(valued(value)).should().notExist().violations()))
    out[`predicate-test-${name}-unread-box-three-valued`] = ({ md }) =>
      answered(() => receipt(md.taskItems(md.corpusFromText(BOXES)).that().satisfy(valued(value)).satisfy(ABLE).should().notExist().violations()))
    out[`predicate-test-${name}-in-documents-token-test`] = ({ md }) => {
      const c = md.corpusFromText(LINKS)
      return answered(() => c.documents().map((d) => md.inDocuments(valued(value)).test({ doc: d })))
    }
    out[`predicate-test-${name}-in-documents-token-undecided`] = ({ md }) => {
      const c = md.corpusFromText(LINKS)
      const token = md.inDocuments({ ...valued(value), undecided: () => [] })
      return answered(() => c.documents().map((d) => [token.test({ doc: d }), members(token.undecided({ doc: d }))]))
    }
  }
  // Finding 5757: `select()` with no options, as JavaScript can call it: the door speaks before
  // `options.label` is read (a first cause `null` throws, a cause refuses), and only a selection it
  // lets through throws reading `label`.
  for (const name of ['null-cause', 'cause-then-null', 'cause', 'true']) {
    const value = VALUES[name]
    out[`predicate-test-${name}-boxes-select-no-options`] = ({ md }) =>
      answered(() => md.taskItems(md.corpusFromText(BOXES)).that().satisfy(valued(value)).satisfy(ABLE).select().elements.map((t) => t.line))
    out[`predicate-test-${name}-boxes-select-no-options-two-valued`] = ({ md }) =>
      answered(() => md.taskItems(md.corpusFromText(BOXES)).that().satisfy(valued(value)).select().elements.map((t) => t.line))
  }
  Object.assign(out, countedScenarios())
  // Finding 5474: the finding of a rule that asserts nothing, as the caller's own object.
  out['assertion-less-docs-violations'] = ({ md }) => answered(() => members(md.docs(md.corpusFromText(LINKS)).that().satisfy(ABLE).should().violations()))
  out['assertion-less-docs-violations-with-id'] = ({ md }) =>
    answered(() => members(md.docs(md.corpusFromText(LINKS)).that().satisfy(ABLE).should().rule({ id: 'my/rule', suggestion: 'do it', docs: 'https://example.com' }).because('a reason').violations()))
  out['assertion-less-gherkin-violations'] = ({ gherkin }) => {
    const dir = mkdtempSync(path.join(tmpdir(), 'eess-host-gherkin-'))
    try {
      writeFileSync(path.join(dir, 'a.feature'), 'Feature: A\n\n  Scenario: one\n    Given a step\n')
      return answered(() => members(gherkin.scenarios(gherkin.features({ roots: ['**/*.feature'], cwd: dir })).should().violations()))
    } finally {
      rmSync(dir, { recursive: true, force: true })
    }
  }
  return out
}
const BOXES = { 'docs/a.md': '# A\n\n- [?] asked, not verified\n- [ ] open\n- [x] done\n' }

/**
 * Findings 5758 and 5759: a cause's member whose `toString`, `valueOf` and `toJSON` say each call
 * (`log`, beside each write on stderr and stdout, in order), so how often and when each reader
 * writes it is part of the answer: stock writes it where each reader reads it (`keyOf`, the door,
 * a lift's `test()`, each format of the report), and what writing it throws is thrown after what
 * the check wrote before its report (an unused exclusion's notice).
 */
const countedMember = (log, name) => ({
  toString() {
    log.push(`${name}.toString`)
    return `${name} ${String(log.length)}`
  },
  valueOf() {
    log.push(`${name}.valueOf`)
    return this
  },
  toJSON(key) {
    log.push(`${name}.toJSON(${String(key)})`)
    return `${name} json ${String(log.length)}`
  },
})
/** `fn()`'s value or what it threw, with `log`: the member's calls and each write, in order. */
function inOrder(fn, log) {
  const [err, std] = [process.stderr.write, process.stdout.write]
  process.stderr.write = (chunk) => {
    log.push(['stderr', String(chunk)])
    return true
  }
  process.stdout.write = (chunk) => {
    log.push(['stdout', String(chunk)])
    return true
  }
  let value
  let threw
  try {
    value = fn()
  } catch (error) {
    threw = { name: error?.name, message: error?.message }
  } finally {
    process.stderr.write = err
    process.stdout.write = std
  }
  return JSON.parse(JSON.stringify({ value, threw, log }))
}
function countedScenarios() {
  const out = {}
  for (const key of ['message', 'element', 'line', 'file']) {
    const at = `predicate-cause-counted-${key}`
    const run = (made) => () => {
      const log = []
      return inOrder(() => made({ ...CAUSE, [key]: countedMember(log, key) }), log)
    }
    const rule = (md, cause) => causing(md, cause).should().resolve()
    out[`${at}-violations`] = ({ md }) => run((cause) => rule(md, cause).violations().map((v) => typeof v[key]))()
    for (const format of [undefined, 'json', 'github']) {
      const named = format === undefined ? '' : `-${format}`
      out[`${at}-check${named}`] = ({ md }) => run((cause) => rule(md, cause).check(format === undefined ? undefined : { format }))()
      out[`${at}-warn${named}`] = ({ md }) => run((cause) => rule(md, cause).warn(format === undefined ? undefined : { format }))()
    }
    out[`${at}-check-excluding`] = ({ md }) => run((cause) => rule(md, cause).excluding('nothing it matches').check())()
    // Finding 5954: a pattern's exclusion writes the member where it tests it.
    out[`${at}-check-excluding-pattern`] = ({ md }) => run((cause) => rule(md, cause).excluding(/nothing it matches/).check())()
    out[`${at}-violations-excluding-a-pattern-it-matches`] = ({ md }) =>
      run((cause) => rule(md, cause).excluding(new RegExp(key)).violations().length)()
    out[`${at}-docs-select`] = ({ md }) => run((cause) => md.docs(md.corpusFromText(LINKS)).that().satisfy(valued([cause])).satisfy(ABLE).select().map((d) => d.relPath))()
    out[`${at}-links-select`] = ({ md }) => run((cause) => md.links(md.corpusFromText(LINKS)).that().satisfy(valued([cause])).satisfy(ABLE).select().map((l) => l.line))()
    out[`${at}-in-documents`] = ({ md }) => run((cause) => md.links(md.corpusFromText(LINKS)).that().satisfy(md.inDocuments(valued([cause]))).should().resolve().violations().length)()
    out[`${at}-in-documents-token-test`] = ({ md }) =>
      run((cause) => {
        const c = md.corpusFromText(LINKS)
        return c.documents().map((d) => md.inDocuments(valued([cause])).test({ doc: d }))
      })()
  }
  // Finding 5759: writing the member throws after the check wrote what comes before its report.
  for (const [name, cause] of [['element-symbol', MEMBER_CAUSES['element-symbol']], ['element-bigint', MEMBER_CAUSES['element-bigint']]]) {
    const rule = (md) => causing(md, cause).should().resolve().excluding('nothing it matches')
    out[`predicate-cause-${name}-check-excluding`] = ({ md }) => inOrder(() => rule(md).check(), [])
    out[`predicate-cause-${name}-warn-excluding`] = ({ md }) => inOrder(() => rule(md).warn(), [])
    out[`predicate-cause-${name}-check-json-excluding`] = ({ md }) => inOrder(() => rule(md).check({ format: 'json' }), [])
    // Finding 5954: writing it where a pattern's exclusion tests it throws there.
    out[`predicate-cause-${name}-check-excluding-pattern`] = ({ md }) =>
      inOrder(() => causing(md, cause).should().resolve().excluding(/nothing it matches/).check(), [])
  }
  Object.assign(out, loggedScenarios())
  Object.assign(out, conditionScenarios())
  Object.assign(out, unregisteredScenarios())
  return out
}

/** A member with its own `replace` (and `toString`), each call said in `log`: GitHub's `escapeGitHub(message)` calls it. */
const replacing = (log, name) => ({
  toString() {
    log.push(`${name}.toString`)
    return `${name} text`
  },
  replace(pattern, by) {
    log.push(`${name}.replace(${String(pattern)}, ${String(by)})`)
    return 'replaced'
  },
})

/**
 * Finding 5863: a hand-written condition's finding whose member is an object (`countedMember`, or
 * one with its own `replace`), through each reader: stock keeps the caller's own value and writes
 * it where each reader reads it (`keyOf` beside a cause, the filters' patterns, each format of the
 * report; GitHub's `escapeGitHub(message)` with no suggestion, reason or docs calls its `replace`).
 */
function conditionScenarios() {
  const out = {}
  const run = (made) => () => {
    const log = []
    return inOrder(() => made(log), log)
  }
  const FINDING = { rule: 'r', element: 'e', file: 'docs/a.md', line: 1, message: 'm' }
  const condition = (log, finding) => ({
    description: 'conditioned',
    evaluate: (els) => {
      log.push(`evaluate ${String(els.length)}`)
      return [finding]
    },
  })
  const conditioned = (md, log, finding) => md.docs(md.corpusFromText(LINKS)).should().satisfy(condition(log, finding))
  const terminals = {
    check: (r) => r.check(),
    'check-json': (r) => r.check({ format: 'json' }),
    'check-github': (r) => r.check({ format: 'github' }),
    warn: (r) => r.warn(),
    'warn-json': (r) => r.warn({ format: 'json' }),
    'warn-github': (r) => r.warn({ format: 'github' }),
    'check-excluding': (r) => r.excluding('nothing it matches').check(),
  }
  for (const key of ['message', 'element', 'line', 'file']) {
    const at = `condition-counted-${key}`
    out[`${at}-violations`] = ({ md }) =>
      run((log) => {
        const made = countedMember(log, key)
        return conditioned(md, log, { ...FINDING, [key]: made, bypassFilters: true })
          .violations()
          .map((v) => ({ keys: Object.keys(v), own: v[key] === made }))
      })()
    for (const [name, terminal] of Object.entries(terminals)) {
      out[`${at}-${name}`] = ({ md }) => run((log) => terminal(conditioned(md, log, { ...FINDING, [key]: countedMember(log, key), bypassFilters: true })))()
    }
  }
  for (const name of ['check', 'check-github', 'warn-github']) {
    out[`condition-replacing-message-${name}`] = ({ md }) => run((log) => terminals[name](conditioned(md, log, { ...FINDING, message: replacing(log, 'message'), bypassFilters: true })))()
  }
  // `undecidedViolations(undecided, context, violations)` keys the condition's configuration findings.
  out['condition-counted-message-with-cause-violations'] = ({ md }) =>
    run((log) =>
      receipt(
        md
          .docs(md.corpusFromText(LINKS))
          .that()
          .satisfy({ description: 'some', test: (d) => (d.relPath === 'docs/a.md' ? true : [CAUSE]) })
          .satisfy(ABLE)
          .should()
          .satisfy(condition(log, { ...FINDING, message: countedMember(log, 'message'), bypassFilters: true }))
          .violations(),
      ),
    )()
  // A finding that is not a configuration finding goes through the filters too (`.excluding()`).
  for (const key of ['message', 'element']) {
    const at = `condition-counted-${key}-unconfigured`
    out[`${at}-violations`] = ({ md }) =>
      run((log) => {
        const made = countedMember(log, key)
        return conditioned(md, log, { ...FINDING, [key]: made })
          .violations()
          .map((v) => ({ keys: Object.keys(v), own: v[key] === made }))
      })()
    out[`${at}-check`] = ({ md }) => run((log) => conditioned(md, log, { ...FINDING, [key]: countedMember(log, key) }).check())()
    out[`${at}-check-github`] = ({ md }) => run((log) => conditioned(md, log, { ...FINDING, [key]: countedMember(log, key) }).check({ format: 'github' }))()
    out[`${at}-check-excluding-pattern`] = ({ md }) => run((log) => conditioned(md, log, { ...FINDING, [key]: countedMember(log, key) }).excluding(/nothing it matches/).check())()
  }
  return out
}

/** The source-text registry's key on `globalThis` (core's `source-roots.ts`, ADR-024). */
const SOURCE_TEXT = Symbol.for('@nielspeter/eess/source-text')
/**
 * `fn()` with no source-text registry in this realm, as in a process that made no text corpus (the
 * rule is made before, so its corpus is registered); the registry is put back after.
 */
function unregistered(fn) {
  const had = Reflect.getOwnPropertyDescriptor(globalThis, SOURCE_TEXT)
  Reflect.deleteProperty(globalThis, SOURCE_TEXT)
  try {
    return fn()
  } finally {
    if (had !== undefined) Reflect.defineProperty(globalThis, SOURCE_TEXT, had)
  }
}

/**
 * Finding 5864: a `file` the host holds (a cause's, a condition's configuration finding's) where no
 * source-text registry exists: stock's waiver scan reads the disk and goes on, and each format of
 * the report reads the `file` (`path.relative`, `v.file === ''`, `toJSON('file')`).
 */
function unregisteredScenarios() {
  const out = {}
  const run = (made) => () => {
    const log = []
    return inOrder(() => made(log), log)
  }
  const terminals = {
    violations: (r) => r.violations().map((v) => typeof v.file),
    check: (r) => r.check(),
    'check-json': (r) => r.check({ format: 'json' }),
    'check-github': (r) => r.check({ format: 'github' }),
    warn: (r) => r.warn(),
    'warn-json': (r) => r.warn({ format: 'json' }),
    'warn-github': (r) => r.warn({ format: 'github' }),
    'check-excluding': (r) => r.excluding('nothing it matches').check(),
  }
  for (const [name, terminal] of Object.entries(terminals)) {
    out[`predicate-cause-counted-file-unregistered-${name}`] = ({ md }) =>
      run((log) => {
        const rule = causing(md, { ...CAUSE, file: countedMember(log, 'file') }).should().resolve()
        return unregistered(() => terminal(rule))
      })()
  }
  const FINDING = { rule: 'r', element: 'e', line: 1, message: 'm', bypassFilters: true }
  for (const name of ['check', 'check-json', 'check-github']) {
    out[`condition-counted-file-unregistered-${name}`] = ({ md }) =>
      run((log) => {
        const rule = md
          .docs(md.corpusFromText(LINKS))
          .should()
          .satisfy({ description: 'conditioned', evaluate: () => [{ ...FINDING, file: countedMember(log, 'file') }] })
        return unregistered(() => terminals[name](rule))
      })()
  }
  return out
}

/**
 * Findings 5873, 5874 and 5875: more readers of a finding's member the host holds, each recorded
 * with the member's calls and every write in order (`countedMember`, `inOrder`). eess's own
 * `Baseline` (`hashViolation`: `${v.element}::${v.message}`), `DiffFilter` (`files.has(v.file)`)
 * and a waiver comment's line test (`commentCoversViolation(comment, v.line)`) over a hand-written
 * condition's finding (5873); a held `file` the waiver scan reads from the disk (a `Buffer`, a
 * `URL`), one that is falsy (`0n`), and one under a registry written past `registerSourceText`
 * (5874); eess's exported formatters called by the caller on what `.violations()` returned (5875).
 * Last of all, as a waiver a comment applies is kept for the rest of the run.
 */
function heldReaderScenarios() {
  const out = {}
  const run = (made) => () => {
    const log = []
    return inOrder(() => made(log), log)
  }
  const FINDING = { rule: 'r', element: 'e', file: 'docs/a.md', line: 1, message: 'm' }
  /** A docs rule over `files` whose condition answers `made(documents)`, the call said in `log`. */
  const conditioned = (md, log, made, files = LINKS) =>
    md
      .docs(md.corpusFromText(files))
      .should()
      .satisfy({
        description: 'conditioned',
        evaluate: (els) => {
          log.push(`evaluate ${String(els.length)}`)
          return [typeof made === 'function' ? made(els) : made]
        },
      })
  // 5875: eess's exported formatters, called by the caller on what `.violations()` returned.
  const FORMATTERS = ['formatViolations', 'formatViolationsPlain', 'formatViolationsJson', 'formatViolationsGitHub']
  for (const key of ['message', 'element', 'line', 'file']) {
    for (const f of FORMATTERS) {
      out[`held-formatter-cause-counted-${key}-${f}`] = ({ md, core }) =>
        run((log) => {
          const found = causing(md, { ...CAUSE, [key]: countedMember(log, key) }).should().resolve().violations()
          log.push(`${f} ${String(found.length)}`)
          return core[f](found)
        })()
    }
  }
  for (const f of FORMATTERS) {
    out[`held-formatter-condition-counted-message-${f}`] = ({ md, core }) =>
      run((log) => {
        const found = conditioned(md, log, { ...FINDING, message: countedMember(log, 'message') }).violations()
        log.push(`${f} ${String(found.length)}`)
        return core[f](found, 'a reason')
      })()
  }
  out['held-formatter-condition-replacing-message-formatViolationsGitHub'] = ({ md, core }) =>
    run((log) => core.formatViolationsGitHub(conditioned(md, log, { ...FINDING, message: replacing(log, 'message') }).violations(), 'warning'))()
  // 5873: eess's own `Baseline` and `DiffFilter` over a finding that is not a configuration finding.
  const NO_BASELINE = '/eess-md-host-scenario-5873/none/baseline.json'
  for (const key of ['element', 'message']) {
    out[`held-baseline-counted-${key}-check`] = ({ md, core }) =>
      run((log) => conditioned(md, log, { ...FINDING, [key]: countedMember(log, key) }).check({ baseline: core.withBaseline(NO_BASELINE) }))()
    out[`held-baseline-counted-${key}-warn`] = ({ md, core }) =>
      run((log) => conditioned(md, log, { ...FINDING, [key]: countedMember(log, key) }).warn({ baseline: core.withBaseline(NO_BASELINE) }))()
  }
  out['held-baseline-counted-message-check-excluding-json'] = ({ md, core }) =>
    run((log) =>
      conditioned(md, log, { ...FINDING, message: countedMember(log, 'message') })
        .excluding('nothing it matches')
        .check({ baseline: core.withBaseline(NO_BASELINE), format: 'json' }),
    )()
  out['held-baseline-symbol-element-check'] = ({ md, core }) =>
    run((log) => conditioned(md, log, { ...FINDING, element: Symbol('e') }).excluding('nothing it matches').check({ baseline: core.withBaseline(NO_BASELINE) }))()
  // A baseline that knows the finding: its hash is `r::e::fixed`'s, the message's own `toString`.
  out['held-baseline-known-message-check'] = ({ md, core }) => {
    const dir = path.join(tmpdir(), 'eess-md-host-scenario-5873')
    mkdirSync(dir, { recursive: true })
    try {
      const file = path.join(dir, 'baseline.json')
      const hash = createHash('sha256').update('r::e::fixed').digest('hex').slice(0, 16)
      writeFileSync(file, JSON.stringify({ generatedAt: '', count: 1, violations: [{ rule: 'r', file: 'docs/a.md', line: 1, hash }] }))
      const fixed = (log) => ({
        toString() {
          log.push('message.toString')
          return 'fixed'
        },
      })
      return run((log) => conditioned(md, log, { ...FINDING, message: fixed(log) }).check({ baseline: core.withBaseline(file) }))()
    } finally {
      rmSync(dir, { recursive: true, force: true })
    }
  }
  const changed = (core, files) => new core.DiffFilter(files === null ? null : new Set(files), 'main')
  out['held-diff-counted-message-check'] = ({ md, core }) => run((log) => conditioned(md, log, { ...FINDING, message: countedMember(log, 'message') }).check({ diff: changed(core, ['docs/a.md']) }))()
  out['held-diff-counted-file-check'] = ({ md, core }) => run((log) => conditioned(md, log, { ...FINDING, file: countedMember(log, 'file') }).check({ diff: changed(core, ['docs/a.md']) }))()
  out['held-diff-counted-file-warn-unknown'] = ({ md, core }) => run((log) => conditioned(md, log, { ...FINDING, file: countedMember(log, 'file') }).warn({ diff: changed(core, null) }))()
  out['held-diff-counted-element-check-baseline'] = ({ md, core }) =>
    run((log) => conditioned(md, log, { ...FINDING, element: countedMember(log, 'element') }).check({ baseline: core.withBaseline(NO_BASELINE), diff: changed(core, ['docs/a.md']) }))()
  // 5874: a `file` the host holds that is falsy (`0n`), where no source-text registry exists.
  const terminals = {
    violations: (r) => r.violations().map((v) => typeof v.file),
    check: (r) => r.check(),
    'check-json': (r) => r.check({ format: 'json' }),
    'check-github': (r) => r.check({ format: 'github' }),
    warn: (r) => r.warn(),
  }
  for (const [name, terminal] of Object.entries(terminals)) {
    out[`held-file-zero-bigint-unregistered-${name}`] = ({ md }) =>
      run((log) => {
        const rule = causing(md, { ...CAUSE, file: 0n }).should().resolve()
        log.push('made')
        return unregistered(() => terminal(rule))
      })()
  }
  out['held-file-zero-bigint-unregistered-condition-check'] = ({ md }) =>
    run((log) => {
      const rule = conditioned(md, log, { ...FINDING, file: 0n })
      return unregistered(() => rule.check())
    })()
  // 5874: a source-text registry written past `registerSourceText` (no shape version; another one).
  const registries = { malformed: () => ({}), 'other-shape': () => ({ version: 2, roots: new Map() }) }
  const registryTerminals = {
    violations: (r, made) => r.violations().map((v) => ({ element: v.element, message: v.message, file: v.file === made ? 'own' : typeof v.file, configuration: v.bypassFilters === true })),
    check: (r) => r.check(),
    'check-json': (r) => r.check({ format: 'json' }),
    'check-github': (r) => r.check({ format: 'github' }),
    'warn-id': (r) => r.rule({ id: 'r' }).warn(),
  }
  for (const [shape, registry] of Object.entries(registries)) {
    for (const [name, terminal] of Object.entries(registryTerminals)) {
      out[`held-file-registry-${shape}-cause-counted-${name}`] = ({ md }) =>
        run((log) => {
          const made = countedMember(log, 'file')
          const rule = causing(md, { ...CAUSE, file: made }).should().resolve()
          return writtenRegistry(registry(), () => terminal(rule, made))
        })()
    }
  }
  out['held-file-registry-malformed-condition-counted-check'] = ({ md }) =>
    run((log) => {
      const rule = conditioned(md, log, { ...FINDING, file: countedMember(log, 'file') })
      return writtenRegistry({}, () => rule.check())
    })()
  // 5873: a waiver comment's line test of a `line` the host holds (the rule's id `r`).
  const BLOCK = { 'docs/a.md': '<!-- eess-exclude-start r: why -->\n# A\n\nText.\n<!-- eess-exclude-end -->\n', 'docs/b.md': '# B\n' }
  const SINGLE = { 'docs/a.md': '<!-- eess-exclude r: why -->\n# A\n', 'docs/b.md': '# B\n' }
  const numbered = (log, n) => ({
    valueOf() {
      log.push('line.valueOf')
      return n
    },
    toString() {
      log.push('line.toString')
      return String(n)
    },
  })
  const lines = {
    counted: (log) => countedMember(log, 'line'),
    'numbered-in': (log) => numbered(log, 3),
    'numbered-out': (log) => numbered(log, 9),
    bigint: () => 3n,
    symbol: () => Symbol('line'),
  }
  const atA = (line) => (els) => ({ ...FINDING, file: els.find((d) => d.relPath === 'docs/a.md')?.file, line })
  for (const [name, line] of Object.entries(lines)) {
    out[`held-waiver-block-line-${name}-check`] = ({ md }) => run((log) => conditioned(md, log, atA(line(log)), BLOCK).rule({ id: 'r' }).check())()
  }
  out['held-waiver-block-line-numbered-in-check-json'] = ({ md }) => run((log) => conditioned(md, log, atA(numbered(log, 3)), BLOCK).rule({ id: 'r' }).check({ format: 'json' }))()
  out['held-waiver-block-line-numbered-in-violations'] = ({ md }) => run((log) => conditioned(md, log, atA(numbered(log, 3)), BLOCK).rule({ id: 'r' }).violations().length)()
  out['held-waiver-single-line-counted-check'] = ({ md }) => run((log) => conditioned(md, log, atA(countedMember(log, 'line')), SINGLE).rule({ id: 'r' }).check())()
  // 5874: a held `file` the waiver scan reads from the disk (no registry): a `Buffer`, a `URL`.
  const files = {
    buffer: () => Buffer.from(DISK_FILE),
    url: (log) => {
      const url = pathToFileURL(DISK_FILE)
      url.toString = () => {
        log.push('file.toString')
        return URL.prototype.toString.call(url)
      }
      return url
    },
  }
  const diskTerminals = {
    violations: (r) => r.violations().length,
    check: (r) => r.check(),
    'check-json': (r) => r.check({ format: 'json' }),
    'id-check': (r) => r.rule({ id: 'r' }).check(),
    'id-warn-github': (r) => r.rule({ id: 'r' }).warn({ format: 'github' }),
    'other-id-check': (r) => r.rule({ id: 'q' }).check(),
  }
  for (const [kind, file] of Object.entries(files)) {
    for (const [name, terminal] of Object.entries(diskTerminals)) {
      out[`held-file-disk-${kind}-cause-${name}`] = ({ md }) =>
        onDisk(() =>
          run((log) => {
            const rule = causing(md, { ...CAUSE, file: file(log) }).should().resolve()
            return unregistered(() => terminal(rule))
          })(),
        )
    }
  }
  for (const [kind, file] of Object.entries(files)) {
    out[`held-file-disk-${kind}-condition-other-line-check`] = ({ md }) =>
      onDisk(() =>
        run((log) => {
          const rule = conditioned(md, log, { ...FINDING, file: file(log), line: 9 }).rule({ id: 'r' })
          return unregistered(() => rule.check())
        })(),
      )
  }
  // Last: a waiver applied to a held `file`, which the run keeps among its comment suppressions.
  for (const [kind, file] of Object.entries(files)) {
    out[`held-file-disk-${kind}-condition-waived-check`] = ({ md }) =>
      onDisk(() =>
        run((log) => {
          const rule = conditioned(md, log, { ...FINDING, file: file(log), line: 3 }).rule({ id: 'r' })
          return unregistered(() => rule.check())
        })(),
      )
  }
  // Finding 5887: the readers of a held `file` left after 5874. A later report in JSON writes the
  // run's comment suppressions (`commentSuppressed`), the held files waived above among them.
  out['held-file-suppressed-later-check-json'] = ({ md }) =>
    run((log) => conditioned(md, log, { ...FINDING, message: 'later' }).rule({ id: 'later' }).check({ format: 'json' }))()
  out['held-file-suppressed-later-warn-json'] = ({ md }) =>
    run((log) => conditioned(md, log, { ...FINDING, message: 'later' }).warn({ format: 'json' }))()
  // A waiver with no reason in a held file the disk reads, under a rule with an id: stock promotes it
  // to an unsuppressable finding whose element writes the file and whose `file` is the caller's.
  const reasonLess = {
    violations: (r) => members(r.violations()),
    check: (r) => r.check(),
    'check-json': (r) => r.check({ format: 'json' }),
    'check-github': (r) => r.check({ format: 'github' }),
  }
  for (const [kind, file] of Object.entries(files)) {
    for (const [name, terminal] of Object.entries(reasonLess)) {
      out[`held-file-disk-${kind}-reasonless-waiver-${name}`] = ({ md }) =>
        onDisk(
          () =>
            run((log) => {
              const rule = conditioned(md, log, { ...FINDING, file: file(log), line: 3 }).rule({ id: 'r' })
              return unregistered(() => terminal(rule))
            })(),
          REASONLESS,
        )
    }
  }
  out['held-file-disk-buffer-reasonless-waiver-no-id-check'] = ({ md }) =>
    onDisk(
      () =>
        run((log) => {
          const rule = conditioned(md, log, { ...FINDING, file: files.buffer(log), line: 3 })
          return unregistered(() => rule.check())
        })(),
      REASONLESS,
    )
  out['held-file-disk-url-reasonless-waiver-other-id-check'] = ({ md }) =>
    onDisk(
      () =>
        run((log) => {
          const rule = conditioned(md, log, { ...FINDING, file: files.url(log), line: 3 }).rule({ id: 'q' })
          return unregistered(() => rule.check())
        })(),
      REASONLESS,
    )
  // `formatViolations(found, reason, { cwd })` of a finding whose `file` is held: stock writes
  // `path.relative(options.cwd, v.file)`, which reads the caller's `cwd` first.
  const CWDS = { text: '/eess-md-host-scenario-5887', number: 7, object: { toString: () => '/x' }, undefined, empty: '' }
  for (const [name, cwd] of Object.entries(CWDS)) {
    out[`held-formatter-cause-counted-file-cwd-${name}`] = ({ md, core }) =>
      run((log) => {
        const rule = causing(md, { ...CAUSE, file: countedMember(log, 'file') }).should().resolve()
        const found = unregistered(() => rule.violations())
        log.push(`formatViolations ${String(found.length)}`)
        return core.formatViolations(found, 'a reason', { cwd })
      })()
    out[`plain-formatter-cause-file-cwd-${name}`] = ({ md, core }) =>
      run((log) => {
        const found = causing(md, CAUSE).should().resolve().violations()
        log.push(`formatViolations ${String(found.length)}`)
        return core.formatViolations(found, 'a reason', { cwd })
      })()
  }
  out['held-formatter-cause-buffer-file-cwd-text'] = ({ md, core }) =>
    onDisk(() =>
      run((log) => {
        const rule = causing(md, { ...CAUSE, file: files.buffer(log) }).should().resolve()
        const found = unregistered(() => rule.violations())
        log.push(`formatViolations ${String(found.length)}`)
        return core.formatViolations(found, 'a reason', { cwd: path.dirname(DISK_FILE) })
      })(),
    )
  out['held-formatter-condition-zero-bigint-file-cwd-number'] = ({ md, core }) =>
    run((log) => {
      const rule = conditioned(md, log, { ...FINDING, file: 0n })
      const found = unregistered(() => rule.violations())
      log.push(`formatViolations ${String(found.length)}`)
      return core.formatViolations(found, 'a reason', { cwd: 7 })
    })()
  return out
}

/**
 * Finding 5888: `describeRule()` of a rule over each of eess-md's builders, each of its methods
 * once (a predicate and a condition where it is both, each form of its arguments that its words
 * read), beside the kernel's own steps (`satisfy`, `andShould`, a misplaced predicate, the rule's
 * metadata), so each method's words are stock's.
 */
function describeRuleScenarios() {
  const DESCRIBED = {
    'docs/a.md': '# A\n\n**State:** Open\n\n## Usage\n\nSee [b](b.md) and `src/x.ts:1`.\n\n- [ ] open\n- [x] done\n\n| Package | Status |\n| --- | --- |\n| a | b |\n',
    'docs/b.md': '# B\n',
  }
  const p = { description: 'valued', test: () => true }
  const q = { description: 'able', test: () => true, undecided: () => [] }
  const cond = { description: 'conditioned', evaluate: () => [] }
  const rules = {
    'docs-resideInFolder': (md, c) => md.docs(c).that().resideInFolder('docs/**').should().notExist(),
    'docs-resideInFile': (md, c) => md.docs(c).that().resideInFile('docs/a.md').should().notExist(),
    'docs-haveNameMatching': (md, c) => md.docs(c).that().haveNameMatching(/^a/i).should().notExist(),
    'docs-haveSection-predicate': (md, c) => md.docs(c).that().haveSection('Usage').should().notExist(),
    'docs-haveSection-predicate-regex-depth': (md, c) => md.docs(c).that().haveSection(/^Us/, { depth: 2 }).should().notExist(),
    'docs-haveSection-predicate-satisfying': (md, c) => md.docs(c).that().haveSection('Usage', { satisfying: p }).should().notExist(),
    'docs-haveSection-condition': (md, c) => md.docs(c).should().haveSection('Usage'),
    'docs-haveSection-condition-depth-satisfying': (md, c) => md.docs(c).should().haveSection(/^Us/, { depth: 2, satisfying: p }),
    'docs-haveField-predicate': (md, c) => md.docs(c).that().haveField({ label: 'State', forms: ['bold'] }).should().notExist(),
    'docs-haveField-predicate-regex': (md, c) => md.docs(c).that().haveField({ label: 'State', forms: ['bold'], oneOf: /^Open$/ }).should().notExist(),
    'docs-haveField-condition': (md, c) => md.docs(c).should().haveField({ label: 'State', forms: ['bold', 'plain'] }),
    'docs-haveField-condition-vocabulary': (md, c) => md.docs(c).should().haveField({ label: 'State', forms: ['bold'], oneOf: md.vocabulary(c, { terms: ['Open'] }) }),
    'docs-haveTitle-predicate': (md, c) => md.docs(c).that().haveTitle().should().notExist(),
    'docs-haveTitle-predicate-named': (md, c) => md.docs(c).that().haveTitle('A').should().notExist(),
    'docs-haveTitle-condition': (md, c) => md.docs(c).should().haveTitle(),
    'docs-haveTitle-condition-regex': (md, c) => md.docs(c).should().haveTitle(/^A/),
    'docs-haveTable': (md, c) => md.docs(c).should().haveTable({ columns: [/^Package$/, /Status/i] }),
    'docs-haveTable-section': (md, c) => md.docs(c).should().haveTable({ section: 'Usage', columns: [/^Package$/] }),
    'docs-haveTable-section-regex': (md, c) => md.docs(c).should().haveTable({ section: /^Us/, columns: [/^Package$/] }),
    'docs-beUniqueBy': (md, c) => md.docs(c).should().beUniqueBy((d) => d.relPath, 'path'),
    'docs-agreeWithFolder-both': (md, c) =>
      md.docs(c).should().agreeWithFolder({ field: { label: 'State', forms: ['bold'] }, groups: [{ values: ['Open'], folders: ['docs/**'] }], direction: 'both' }),
    'docs-agreeWithFolder-left-to-right': (md, c) =>
      md.docs(c).should().agreeWithFolder({ field: { label: 'State', forms: ['bold'] }, groups: [{ values: ['Open'], folders: ['docs/**'] }], direction: 'left-to-right' }),
    'docs-agreeWithFolder-right-to-left': (md, c) =>
      md.docs(c).should().agreeWithFolder({ field: { label: 'State', forms: ['bold'] }, groups: [{ values: ['Open'], folders: ['docs/**'] }], direction: 'right-to-left' }),
    'docs-agreeWithPath': (md, c) => md.docs(c).should().agreeWithPath({ path: /(?<value>[a-z]+)\.md$/, title: /^(?<value>\w+)/ }),
    'docs-notExist': (md, c) => md.docs(c).should().notExist(),
    'sections-areNamed': (md, c) => md.sections(c).that().areNamed('Usage').should().notExist(),
    'sections-areNamed-regex': (md, c) => md.sections(c).that().areNamed(/^Us/).should().notExist(),
    'sections-areAtDepth': (md, c) => md.sections(c).that().areAtDepth(2).should().notExist(),
    'sections-areInSection': (md, c) => md.sections(c).that().areInSection('A').should().notExist(),
    'sections-areInSection-regex': (md, c) => md.sections(c).that().areInSection(/^A$/).should().notExist(),
    'sections-haveSubsection-predicate': (md, c) => md.sections(c).that().haveSubsection('Usage').should().notExist(),
    'sections-haveSubsection-predicate-depth': (md, c) => md.sections(c).that().haveSubsection(/^Us/, { depth: 2 }).should().notExist(),
    'sections-haveSubsection-condition': (md, c) => md.sections(c).that().areAtDepth(1).should().haveSubsection('Usage'),
    'sections-haveSubsection-condition-depth': (md, c) => md.sections(c).that().areAtDepth(1).should().haveSubsection('Usage', { depth: 2 }),
    'sections-haveTable': (md, c) => md.sections(c).that().areNamed('Usage').should().haveTable({ columns: [/^Package$/, /^Status$/] }),
    'sections-haveContent-predicate': (md, c) => md.sections(c).that().haveContent().should().notExist(),
    'sections-haveContent-condition': (md, c) => md.sections(c).should().haveContent(),
    'sections-haveCodeBlock-predicate': (md, c) => md.sections(c).that().haveCodeBlock().should().notExist(),
    'sections-haveCodeBlock-condition-lang': (md, c) => md.sections(c).should().haveCodeBlock({ lang: 'ts' }),
    'sections-haveListItem-predicate': (md, c) => md.sections(c).that().haveListItem().should().notExist(),
    'sections-haveListItem-condition': (md, c) => md.sections(c).should().haveListItem(),
    'sections-haveLink-predicate': (md, c) => md.sections(c).that().haveLink().should().notExist(),
    'sections-haveLink-condition': (md, c) => md.sections(c).should().haveLink(),
    'sections-haveCodePointer-predicate': (md, c) => md.sections(c).that().haveCodePointer().should().notExist(),
    'sections-haveCodePointer-condition': (md, c) => md.sections(c).should().haveCodePointer(),
    'sections-notExist': (md, c) => md.sections(c).should().notExist(),
    'links-areInternal': (md, c) => md.links(c).that().areInternal().should().resolve(),
    'links-areExternal': (md, c) => md.links(c).that().areExternal().should().notExist(),
    'links-areLabelled': (md, c) => md.links(c).that().areLabelled('State').should().resolve(),
    'links-areInSection': (md, c) => md.links(c).that().areInSection('Usage').should().resolve(),
    'links-areInSection-regex': (md, c) => md.links(c).that().areInSection(/^Us/).should().resolve(),
    'links-resolve': (md, c) => md.links(c).should().resolve(),
    'links-resolve-options': (md, c) => md.links(c).should().resolve({ tryExtensions: ['.md'], tryIndex: 'index.md' }),
    'links-haveLiveTargets': (md, c) => md.links(c).that().haveLiveTargets().should().beLinkedBack(),
    'links-haveLiveTargets-options': (md, c) => md.links(c).that().haveLiveTargets({ tryExtensions: ['.md'] }).should().beLinkedBack({ tryExtensions: ['.md'] }),
    'links-beLinkedBack': (md, c) => md.links(c).should().beLinkedBack(),
    'links-notExist': (md, c) => md.links(c).that().areExternal().should().notExist(),
    'pointers-areLive': (md, c) => md.pointers(c).that().areLive().should().resolve(),
    'pointers-areFrozen': (md, c) => md.pointers(c).that().areFrozen().should().notExist(),
    'pointers-resolve': (md, c) => md.pointers(c).should().resolve(),
    'pointers-resolve-options': (md, c) => md.pointers(c).should().resolve({ paths: 'exact' }),
    'pointers-notExist': (md, c) => md.pointers(c).should().notExist(),
    'taskItems-areOpen': (md, c) => md.taskItems(c).that().areOpen().should().notExist(),
    'taskItems-areChecked': (md, c) => md.taskItems(c).that().areChecked().should().notExist(),
    'taskItems-haveTextMatching-predicate': (md, c) => md.taskItems(c).that().haveTextMatching(/open/i).should().notExist(),
    'taskItems-haveTextMatching-condition': (md, c) => md.taskItems(c).that().areChecked().should().haveTextMatching(/^done$/),
    'taskItems-notExist': (md, c) => md.taskItems(c).should().notExist(),
    'mentions-resideInFile': (md, c) => md.mentions(c, { pattern: /\bB\b/g }).that().resideInFile('docs/a.md').should().beLinked(),
    'mentions-resideInFolder': (md, c) => md.mentions(c, { pattern: /\bB\b/g }).that().resideInFolder('docs/**').should().notExist(),
    'mentions-beLinked': (md, c) => md.mentions(c, { pattern: /\bB\b/g }).should().beLinked(),
    'mentions-appearInTheCitedFile': (md, c) => md.mentions(c, { pattern: /`(?<name>\w+)` in `(?<path>[^`]+)`/g, keepBackticks: true }).should().appearInTheCitedFile(),
    'mentions-notExist': (md, c) => md.mentions(c, { pattern: /\bB\b/g }).should().notExist(),
    'terms-resideInFile': (md, c) => md.terms(c, { label: /^State$/ }).that().resideInFile('docs/a.md').should().resolveAgainst(/^Open$/),
    'terms-resolveAgainst-vocabulary': (md, c) => md.terms(c, { label: /^State$/ }).should().resolveAgainst(md.vocabulary(c, { terms: ['Open'] })),
    'terms-beUniqueBy': (md, c) => md.terms(c, { label: /^State$/ }).should().beUniqueBy((t) => t.value, 'value'),
    'terms-notExist': (md, c) => md.terms(c, { label: /^State$/ }).should().notExist(),
    'fields-resolveAgainst': (md, c) => md.fields(c, { label: 'State', forms: ['bold'] }).that().resideInFile('docs/**').should().resolveAgainst(/^(Open|Done)$/),
    'fields-beUniqueBy': (md, c) => md.fields(c, { label: 'State', forms: ['bold'] }).should().beUniqueBy((t) => t.value, 'state'),
    'rows-notExist': (md, c) => md.rows(c, { columns: { pkg: /^Package$/ } }).should().notExist(),
    'rows-satisfy': (md, c) => md.rows(c, { section: 'Usage', columns: { pkg: /^Package$/ } }).that().satisfy(p).should().satisfy(cond),
    'links-the-finding-s-example': (md, c) => md.links(c).that().satisfy(p).satisfy(q).should().resolve(),
    'links-interleaved': (md, c) => md.links(c).that().areInternal().satisfy(p).areInSection('Usage').should().resolve().andShould().satisfy(cond),
    'links-no-condition': (md, c) => md.links(c).that().areInternal().satisfy(p),
    'links-only-should': (md, c) => md.links(c).should(),
    'links-misplaced-predicate': (md, c) => md.links(c).should().resolve().areInternal(),
    'links-two-shoulds': (md, c) => md.links(c).should().resolve().should().beLinkedBack(),
    'links-with-metadata': (md, c) =>
      md.links(c).that().areInternal().should().resolve().rule({ id: 'md/links-resolve', suggestion: 'fix the link', docs: 'https://example.com' }).because('links rot'),
    'links-in-documents': (md, c) => md.links(c).that().satisfy(md.inDocuments(md.predicateHaveField({ label: 'State', forms: ['bold'] }))).should().resolve(),
    'docs-combined': (md, c, core) => md.docs(c).that(core.not(core.or(md.areLive(), p))).should().haveTitle().andShould().haveSection('Usage'),
    'docs-combined-satisfy': (md, c, core) => md.docs(c).that().satisfy(core.not(core.or(md.areLive(), p))).resideInFolder('docs/**').should().haveTitle(),
    'sections-combined-satisfy': (md, c, core) => md.sections(c).that().satisfy(core.and(p, q)).areAtDepth(2).should().haveLink(),
    'sections-combined': (md, c, core) => md.sections(c).that(core.and(p, q)).haveContent().should().haveLink().andShould().satisfy(cond),
  }
  const out = {}
  for (const [name, made] of Object.entries(rules)) {
    out[`describe-rule-${name}`] = ({ md, core }) => answered(() => made(md, md.corpusFromText(DESCRIBED), core).describeRule())
  }
  // codeBlocks(parsed): a parse is asynchronous; its rule is not.
  const parser = { name: 'probe', version: '1.2.3', canaries: [{ text: 'bad', expect: 'invalid' }], parse: (texts) => texts.map(() => ({ outcome: 'valid' })) }
  const blocks = {
    'resideInFile': (b) => b.that().resideInFile('docs/a.md').should().parse(),
    'resideInFolder': (b) => b.that().resideInFolder('docs/**').should().notExist(),
    'parse': (b) => b.should().parse(),
    'notExist': (b) => b.should().notExist(),
  }
  for (const [name, made] of Object.entries(blocks)) {
    out[`describe-rule-codeBlocks-${name}`] = async ({ md }) => {
      const parsed = await md.parseCodeBlocks(md.corpusFromText({ 'docs/a.md': '# A\n\n```ts\nx\n```\n' }), { language: 'ts', parser })
      return answered(() => made(md.codeBlocks(parsed)).describeRule())
    }
  }
  return out
}

/** A waiver of the rule `r` that states no reason, above the third line (finding 5887). */
const REASONLESS = '# A\n<!-- eess-exclude r -->\nSee.\n'

/** A file on the disk with a waiver for the rule `r` above its third line (finding 5874). */
const DISK_FILE = path.join(tmpdir(), 'eess-md-host-scenario-5874', 'a.md')
function onDisk(fn, text = '# A\n<!-- eess-exclude r: why -->\nSee.\n') {
  mkdirSync(path.dirname(DISK_FILE), { recursive: true })
  writeFileSync(DISK_FILE, text)
  try {
    return fn()
  } finally {
    rmSync(path.dirname(DISK_FILE), { recursive: true, force: true })
  }
}

/** `fn()` under `registry` on `globalThis`, as code written past `registerSourceText` leaves it; the registry is put back after. */
function writtenRegistry(registry, fn) {
  const had = Reflect.getOwnPropertyDescriptor(globalThis, SOURCE_TEXT)
  Reflect.defineProperty(globalThis, SOURCE_TEXT, { value: registry, writable: true, configurable: true, enumerable: false })
  try {
    return fn()
  } finally {
    Reflect.deleteProperty(globalThis, SOURCE_TEXT)
    if (had !== undefined) Reflect.defineProperty(globalThis, SOURCE_TEXT, had)
  }
}

/** A predicate that says each `test` call (`log`, `as(element)`), then answers `made(element)`. */
const logged = (log, as, made) => ({
  description: 'logged',
  test: (e) => {
    log.push(`test ${as(e)}`)
    return made(e)
  },
})
const boxOf = (t) => `${String(t.line)} ${t.state}`
const BOXES_TWO_UNREAD = { 'docs/a.md': '# A\n\n- [?] asked\n- [ ] open\n- [~] tilde\n- [x] done\n' }

/**
 * Findings 5848 to 5850: what a caller's functions are called with, how often and in what order,
 * beside the writes of a cause's member and of the report (`inOrder`'s log): each reader asks only
 * what stock's asks, where stock asks it.
 */
function loggedScenarios() {
  const out = {}
  const run = (made) => () => {
    const log = []
    return inOrder(() => made(log), log)
  }
  // Finding 5848: `select()` partitions the read boxes only; a rule's own round reads the unread
  // ones too (`inScope`, state by state).
  for (const [name, three] of [['two-valued', false], ['three-valued', true]]) {
    const boxes = (md, log, files = BOXES) => {
      let b = md.taskItems(md.corpusFromText(files)).that().satisfy(logged(log, boxOf, () => true))
      if (three) b = b.satisfy(ABLE)
      return b
    }
    out[`logged-boxes-select-${name}`] = ({ md }) => run((log) => boxes(md, log).select({ label: 'box', identify: (t) => ({ name: String(t.line) }) }).elements.map((t) => t.line))()
    out[`logged-boxes-select-no-options-${name}`] = ({ md }) => run((log) => boxes(md, log).select().elements.map((t) => t.line))()
    out[`logged-boxes-violations-${name}`] = ({ md }) => run((log) => receipt(boxes(md, log).should().notExist().violations()))()
    out[`logged-boxes-condition-violations-${name}`] = ({ md }) =>
      run((log) => receipt(boxes(md, log).should().satisfy({ description: 'evaluated', evaluate: (els) => (log.push(`evaluate ${String(els.length)}`), []) }).violations()))()
    out[`logged-boxes-two-unread-violations-${name}`] = ({ md }) => run((log) => receipt(boxes(md, log, BOXES_TWO_UNREAD).should().notExist().violations()))()
  }
  // Finding 5849: `liftToDocument`'s `test()` refuses the first document's causes, and the rule ends.
  out['logged-in-documents-refuses'] = ({ md }) =>
    run((log) => receipt(md.links(md.corpusFromText(LINKS)).that().satisfy(md.inDocuments(logged(log, (d) => d.relPath, () => [CAUSE]))).should().resolve().violations()))()
  out['logged-in-documents-refuses-both-linked'] = ({ md }) =>
    run((log) =>
      receipt(
        md
          .links(md.corpusFromText({ 'docs/a.md': '# A\n\n[b](b.md)\n', 'docs/b.md': '# B\n\n[a](a.md)\n' }))
          .that()
          .satisfy(md.inDocuments(logged(log, (d) => d.relPath, () => [CAUSE])))
          .should()
          .resolve()
          .violations(),
      ),
    )()
  out['logged-in-documents-refuses-counted'] = ({ md }) =>
    run((log) =>
      receipt(md.links(md.corpusFromText(LINKS)).that().satisfy(md.inDocuments(logged(log, (d) => d.relPath, () => [{ ...CAUSE, message: countedMember(log, 'message') }]))).should().resolve().violations()),
    )()
  // Finding 5850: a selection's causes keyed, then the unread boxes asked (`inScope`).
  for (const key of ['message', 'file']) {
    out[`logged-boxes-cause-counted-${key}-violations`] = ({ md }) =>
      run((log) => {
        const cause = { ...CAUSE, [key]: countedMember(log, key) }
        return receipt(md.taskItems(md.corpusFromText(BOXES)).that().satisfy(logged(log, boxOf, (t) => (t.state === 'unjudged' ? true : [cause]))).satisfy(ABLE).should().notExist().violations())
      })()
  }
  // Finding 5850: `undecidedViolations` with no causes keys nothing, not even what was reported.
  out['logged-boxes-cause-counted-message-unread-decided-violations'] = ({ md }) =>
    run((log) => {
      const cause = { ...CAUSE, message: countedMember(log, 'message') }
      return receipt(md.taskItems(md.corpusFromText(BOXES)).that().satisfy(logged(log, boxOf, (t) => (t.line === 3 ? true : [cause]))).satisfy(ABLE).should().notExist().violations())
    })()
  // Finding 5850: `unnamedFormFindings`' `said`: each cause's finding written again.
  const FIELDS = { 'docs/a.md': '# A\n\n**State:** open\n\n## State: beta\n' }
  out['logged-fields-unread-cause-counted-violations'] = ({ md }) =>
    run((log) => {
      const cause = { ...CAUSE, message: countedMember(log, 'message') }
      const c = md.corpusFromText(FIELDS)
      return members(md.fields(c, { label: 'State', forms: ['bold'] }).that().satisfy(logged(log, (t) => `${String(t.line)} ${t.raw}`, () => [cause])).satisfy(ABLE).should().resolveAgainst(/^open$/).violations())
    })()
  // Finding 5850: a caller's own `filterNew`/`filterToChanged`, beside the notice of an unused
  // exclusion and the report's writes.
  for (const [name, options] of [
    ['filter-new', (log) => ({ baseline: { filterNew: (vs) => (log.push(`filterNew ${String(vs.length)}`), vs) } })],
    ['filter-to-changed', (log) => ({ diff: { filterToChanged: (vs) => (log.push(`filterToChanged ${String(vs.length)}`), vs) } })],
  ]) {
    for (const key of ['message', 'element']) {
      out[`logged-cause-counted-${key}-check-excluding-${name}`] = ({ md }) =>
        run((log) => causing(md, { ...CAUSE, [key]: countedMember(log, key) }).should().resolve().excluding('nothing it matches').check(options(log)))()
    }
    out[`logged-check-excluding-${name}`] = ({ md }) => run((log) => md.links(md.corpusFromText(LINKS)).should().resolve().excluding('nothing it matches').check(options(log)))()
  }
  return out
}

export const scenarios = {
  /** Finding 4991: 16 declared values and a 17th, a document's, each handed to `normalize`. */
  'agreeWithFolder-normalize-of-seventeen-values': ({ md }) => {
    const files = { 'work/a/0001.md': record('A0'), 'work/b/0002.md': record('Seventeen'), 'work/c/0003.md': record('c3'), 'work/d/0004.md': record('D9') }
    const groups = ['a', 'b', 'c', 'd'].map((g) => ({ values: [0, 1, 2, 3].map((i) => `${g.toUpperCase()}${String(i)}`), folders: [`work/${g}/**`] }))
    return folderAgreement(md, files, groups, (v) => v.toLowerCase())
  },

  /** Finding 4991: the caller's `value` cuts each field first; then 20 distinct values are normalized. */
  'agreeWithFolder-value-and-normalize-of-twenty-documents': ({ md }) => {
    const handed = []
    const files = Object.fromEntries(Array.from({ length: 20 }, (_, i) => [`work/${i % 2 === 0 ? 'open' : 'done'}/${String(i).padStart(4, '0')}.md`, record(`${i % 3 === 0 ? 'Done' : 'Open'}${String(i)} (note)`)]))
    const groups = [{ values: ['Open'], folders: ['work/open/**'] }, { values: ['Done'], folders: ['work/done/**'] }]
    const o = {
      field: { label: 'State', forms: ['bold'], value: recording(handed, (raw) => raw.trim().split(' ')[0], 'value:') },
      groups,
      direction: 'both',
      normalize: recording(handed, (v) => v.replace(/\d+$/, '').toLowerCase(), 'normalize:'),
    }
    return answered(() => receipt(md.docs(md.corpusFromText(files)).should().agreeWithFolder(o).violations()), handed)
  },

  /**
   * Finding 5460: two values that collide after `normalize`: eess-md hands it the values up to the
   * collision and refuses; the native reading asks every declared value in one round.
   */
  'agreeWithFolder-normalize-collision': ({ md }) => {
    const groups = [{ values: ['Open', 'Ready'], folders: ['work/a/**'] }, { values: ['OPEN', 'Later'], folders: ['work/b/**'] }]
    return folderAgreement(md, { 'work/a/1.md': record('Open') }, groups, (v) => v.toLowerCase())
  },

  /** Finding 4992: `normalize` answering text, `undefined`, `null`, numbers and `true`/`false` as `Map` keys. */
  'agreeWithFolder-normalize-of-non-text': ({ md }) => {
    const made = { One: 1, Uno: '1', None: undefined, Nothing: null, Yes: true, Nan: Number.NaN, NotANumber: Number.NaN, Text: 'undefined' }
    const files = Object.fromEntries(Object.keys(made).map((k, i) => [`work/${k.toLowerCase()}/${String(i)}.md`, record(k)]))
    const groups = [
      { values: ['One'], folders: ['work/one/**'] },
      { values: ['Uno'], folders: ['work/uno/**'] },
      { values: ['None'], folders: ['work/none/**'] },
      { values: ['Nothing'], folders: ['work/nothing/**'] },
      { values: ['Yes'], folders: ['work/yes/**'] },
      { values: ['Nan'], folders: ['work/nan/**', 'work/notanumber/**'] },
      { values: ['Text'], folders: ['work/text/**'] },
    ]
    return folderAgreement(md, files, groups, (v) => made[v])
  },

  /** Finding 4991: `resolveAgainst(vocabulary({ terms, normalize }))` over 18 distinct values. */
  'vocabulary-normalize-of-eighteen-values': ({ md }) => {
    const files = Object.fromEntries(Array.from({ length: 18 }, (_, i) => [`d${String(i).padStart(2, '0')}.md`, record(`V${String(i)}`)]))
    const terms = ['v0', 'V1', 'v17']
    const field = { label: 'State', forms: ['bold'] }
    return hostRule(
      md,
      files,
      [(t) => t.toLowerCase()],
      [{ name: 'fields', args: [{ corpus: 'c' }, field] }, { name: 'should', args: [] }, { name: 'resolveAgainst', args: [{ chain: [{ name: 'vocabulary', args: [{ corpus: 'c' }, { terms, normalize: fn(0) }] }] }] }],
      (c, [normalize]) => md.fields(c, field).should().resolveAgainst(md.vocabulary(c, { terms, normalize })),
    )
  },

  /** Finding 4991: `haveField({ oneOf: vocabulary })` as a predicate and as the condition, 17 documents. */
  'haveField-oneOf-vocabulary-normalize-of-seventeen-documents': ({ md }) => {
    const files = Object.fromEntries(Array.from({ length: 17 }, (_, i) => [`d${String(i).padStart(2, '0')}.md`, `# D\n\n**State:** S${String(i % 5)}\n\n**Owner:** O${String(i)}\n`]))
    const vocabulary = (terms, id) => ({ chain: [{ name: 'vocabulary', args: [{ corpus: 'c' }, { terms, normalize: fn(id) }] }] })
    const [states, owners] = [['s1', 's2'], ['o3', 'o4', 'o5', 'o16']]
    return hostRule(
      md,
      files,
      [(t) => `state:${t.toLowerCase()}`, (t) => `owner:${t.toLowerCase()}`],
      [
        { name: 'docs', args: [{ corpus: 'c' }] },
        { name: 'that', args: [{ chain: [{ name: 'predicateHaveField', args: [{ label: 'State', forms: ['bold'], oneOf: vocabulary(states, 0) }] }] }] },
        { name: 'should', args: [] },
        { name: 'haveField', args: [{ label: 'Owner', forms: ['bold'], oneOf: vocabulary(owners, 1) }] },
      ],
      (c, [state, owner]) =>
        md
          .docs(c)
          .that(md.predicateHaveField({ label: 'State', forms: ['bold'], oneOf: md.vocabulary(c, { terms: states, normalize: state }) }))
          .should()
          .haveField({ label: 'Owner', forms: ['bold'], oneOf: md.vocabulary(c, { terms: owners, normalize: owner }) }),
    )
  },

  /** Finding 4992: a `normalize` answering `undefined` on both sides: they agree. */
  'agreeWithPath-normalize-undefined': ({ md }) => pathAgreement(md, notes([['abc', 'xyz'], ['007', 'x7']]), (v) => v.match(/\d+/)?.[0]),

  /** Finding 4992: `Number`, `NaN` on both sides: they never agree; numbers compare as numbers. */
  'agreeWithPath-normalize-number': ({ md }) =>
    pathAgreement(md, notes([['abc', 'abc'], ['007', '7'], ['1.50', '1.5'], ['2', '3'], ['1e21', '1000000000000000000000'], ['-0', '0'], ['0x10', '16']]), Number),

  /** Finding 4992: `null`, `true`/`false`, the text `undefined` and `undefined`, and the empty text. */
  'agreeWithPath-normalize-other-values': ({ md }) => {
    const made = { nul: null, yes: true, no: false, txt: 'undefined', und: undefined, emp: '' }
    return pathAgreement(md, notes([['nul', 'nul'], ['yes', 'no'], ['yes', 'yes'], ['txt', 'und'], ['emp', 'yes'], ['und', 'und']]), (v) => made[v])
  },

  /** Finding 4992: `Infinity` and `-Infinity`, read as the numbers they are. */
  'agreeWithPath-normalize-infinity': ({ md }) => {
    const made = { inf: Infinity, neg: -Infinity, big: 1e400 }
    return pathAgreement(md, notes([['inf', 'big'], ['inf', 'neg']]), (v) => made[v])
  },

  /** Finding 4993: an override key no rule of the preset has: a line on stderr. */
  'adrEnforcement-unknown-override-key': ({ md, adr }) => adrCall(md, adr, { overrides: { 'adr/valid-tier': 'off', 'adr/nothing': 'warn' }, report: 'return' }),

  /** Finding 4993: a rule overridden `warn`: its findings written on stderr, not returned. */
  'adrEnforcement-warn-override': ({ md, adr }) => adrCall(md, adr, { overrides: { 'adr/valid-tiers': 'warn', 'adr/enforcement-declared': 'warn' }, report: 'return' }),

  /** Finding 4993: both, and the report `finishPreset` writes before it throws. */
  'adrEnforcement-warn-override-and-report': ({ md, adr }) => adrCall(md, adr, { overrides: { 'adr/valid-tiers': 'warn', 'adr/typo': 'off' } }),

  ...corpusScenarios,
  ...valueScenarios(),
  ...causeScenarios(),
  ...heldReaderScenarios(),
  ...describeRuleScenarios(),
  ...outsideRuleScenarios(),
  ...thinHostScenarios(),
  ...unclosedFenceScenarios(),
}

/**
 * Finding 5956 (steps 6b, 6c, 6e): what core decided in JavaScript before the kernel did, asked
 * through the host as a caller asks it: `dispatchRule` of a caller's builder under each severity
 * and override, `validateOverrides`' lines, `registerSourceText`'s refusals and claims, and
 * `predicateHaveField(...).test()` of a document it cannot judge, asked in a caller's own predicate.
 */
function thinHostScenarios() {
  const UNDECIDED = { 'README.md': '# R\n\n**Status:** a\n**Status:** b\n', 'bugs/done.md': '# D\n\n**Status:** done\n', 'bugs/live.md': '# L\n\n**Status:** open\n' }
  const finding = (element, configuration) => ({ rule: 'r', element, file: `${element}.ts`, line: 1, message: `m ${element}`, ...(configuration ? { bypassFilters: true } : {}) })
  const builder = (core, seen) => ({
    rule(m) {
      seen.push(m)
      return { violations: () => core.collectResult([finding('a', false), finding('b', true)], { examined: 2 }) }
    },
  })
  const dispatched = (core, rule, severity, overrides) =>
    answered(() => {
      const seen = []
      const got = core.dispatchRule(builder(core, seen), rule, severity, overrides)
      return { ...receipt(got), seen, evidence: { examined: got.examined, notRun: got.notRun ?? null, declaredEmpty: got.declaredEmpty ?? null } }
    })
  const ROOT = '/eess-md-host-scenario-5956'
  const refusal = (coreInternal, root, files) =>
    answered(() => {
      coreInternal.registerSourceText(root, files)
      return 'claimed'
    })
  return {
    'dispatchRule-error': ({ core }) => dispatched(core, 'x/a', 'error', undefined),
    'dispatchRule-warn': ({ core }) => dispatched(core, { id: 'x/b', because: 'why' }, 'warn', undefined),
    'dispatchRule-off-by-override': ({ core }) => dispatched(core, 'x/c', 'error', { 'x/c': 'off' }),
    'dispatchRule-warn-by-override': ({ core }) => dispatched(core, 'x/d', 'error', { 'x/d': 'warn', 'x/e': 'off' }),
    'dispatchRule-override-not-a-severity': ({ core }) => dispatched(core, 'x/f', 'warn', { 'x/f': 5 }),
    'dispatchRule-null-override': ({ core }) => dispatched(core, 'x/g', 'off', { 'x/g': null }),
    'validateOverrides-unknown-keys': ({ core }) => answered(() => core.validateOverrides({ 'x/a': 'off', typo: 'warn', other: 'error' }, ['x/a', 'x/b'])),
    'validateOverrides-none': ({ core }) => answered(() => [core.validateOverrides(undefined, ['x/a']), core.validateOverrides({}, [])]),
    'registerSourceText-relative-root': ({ coreInternal }) => refusal(coreInternal, 'virtual/a', { 'a.md': '# A\n' }),
    'registerSourceText-root-on-disk': ({ coreInternal }) => refusal(coreInternal, '/', { 'a.md': '# A\n' }),
    'registerSourceText-bad-keys': ({ coreInternal }) =>
      ['../a.md', 'a\\b.md', '/a.md', 'a//b.md', './a.md', ''].map((key) => refusal(coreInternal, `${ROOT}/keys`, { [key]: '# A\n' })),
    'registerSourceText-text-not-a-string': ({ coreInternal }) => refusal(coreInternal, `${ROOT}/texts`, { 'a.md': 1 }),
    'registerSourceText-claimed-again-and-overlapping': ({ coreInternal }) => [
      refusal(coreInternal, `${ROOT}/claimed/`, { 'a.md': '# A\n' }),
      refusal(coreInternal, `${ROOT}/claimed`, { 'a.md': '# A\n' }),
      refusal(coreInternal, `${ROOT}/claimed`, { 'a.md': '# B\n' }),
      refusal(coreInternal, `${ROOT}/claimed/inner`, { 'a.md': '# A\n' }),
      refusal(coreInternal, ROOT, { 'a.md': '# A\n' }),
    ],
    'registerSourceText-under-a-written-registry': ({ coreInternal }) =>
      [{}, null, 'text', { version: 2, roots: new Map() }, { version: 1, roots: new Map([['/x', 'not a map']]) }].map((r) =>
        writtenRegistry(r, () => refusal(coreInternal, `${ROOT}/written`, { 'a.md': '# A\n' })),
      ),
    'predicateHaveField-test-in-a-caller-s-predicate': ({ md }) => {
      const done = md.predicateHaveField({ label: 'Status', forms: ['bold'], oneOf: /^done$/ })
      return answered(() => receipt(md.docs(md.corpusFromText(UNDECIDED)).that().satisfy({ description: 'wrapped', test: (d) => done.test(d) }).should().notExist().violations()))
    },
    // Finding 5967: `check` and `warn` with `format: 'auto'` under `GITHUB_ACTIONS=true`: the terminal report.
    'check-and-warn-format-auto-under-github-actions': ({ md }) => {
      const had = process.env.GITHUB_ACTIONS
      process.env.GITHUB_ACTIONS = 'true'
      const out = []
      const write = process.stdout.write
      process.stdout.write = (chunk) => {
        out.push(String(chunk))
        return true
      }
      try {
        const rule = () => md.docs(md.corpusFromText({ 'a.md': '# A\n' })).should().haveSection('Usage')
        return [answered(() => rule().check({ format: 'auto' })), answered(() => rule().warn({ format: 'auto' })), out]
      } finally {
        process.stdout.write = write
        if (had === undefined) delete process.env.GITHUB_ACTIONS
        else process.env.GITHUB_ACTIONS = had
      }
    },
    'inDocuments-of-predicateHaveField-test-in-a-caller-s-predicate': ({ md }) => {
      const lifted = md.inDocuments(md.predicateHaveField({ label: 'Status', forms: ['bold'], oneOf: /^done$/ }))
      return answered(() => receipt(md.sections(md.corpusFromText(UNDECIDED)).that().satisfy({ description: 'wrapped', test: (s) => lifted.test(s) }).should().notExist().violations()))
    },
  }
}

/** Records that link one another by number and title, and a page of mentions in sections (findings 5939, 5940). */
const TITLED = {
  'docs/r/0001.md': '# REC-0001 Alpha plan\n\n**State:** Open\n',
  'docs/r/0002.md': '# REC-0002 Beta plan\n\n**State:** Closed\n**State:** Open\n',
  'docs/notes.md':
    '# Notes\n\nSee [REC-0001 Alpha plan](r/0001.md), [REC-0002](r/0002.md) and [rec-0002 beta  plan](r/0002.md).\n\n' +
    '## Received\n\n- [ ] REC-0001 handed on to [the REC-0002 Beta plan](r/0002.md)\n- [x] done, [REC-0001](r/0001.md)\n\n' +
    '### Deeper\n\n- [ ] [REC-0001 Alpha plan](r/0001.md)\n\n## Other\n\nREC-0002 plain, [REC-0001](r/0001.md).\n\n## Received late\n\n- [ ] [REC-0002 Beta plan](r/0002.md)\n',
  'docs/skip.md': '# Skip\n\n[REC-0001 Alpha plan](r/0001.md)\n',
}
const REC = /REC-\d{4}/gi

/** Each line of a document, from 0 to one past its last: what a caller asks of `{ doc, line }`. */
const linesOf = (doc) => Array.from({ length: doc.text.split('\n').length + 2 }, (_, line) => line)

/**
 * Findings 5939 and 5940: what a caller asks outside a rule of the elements a `select()` handed out,
 * of an element it made on a line of a document, and of a copy it made of a document.
 */
function outsideRuleScenarios() {
  const tokens = (md) => ({
    title: md.areInTitleLinks(),
    prefixed: md.areInTitleLinks({ linkPrefix: /^the /i, titlePrefix: /^REC-\d{4} / }),
    received: md.inSections(md.and(md.sectionsAtDepth(2), md.sectionsNamed(/^Received\b/i))),
    deeper: md.inSections(md.sectionsNamed('Deeper')),
  })
  return {
    /**
     * Finding 5939: tokens asked of each mention a `select()` handed out, its selection holding a
     * function the caller wrote: one token asked of every mention, one made again for each, and
     * tokens of each kind, each asked twice.
     */
    'token-test-of-each-selected-mention': ({ md }) => {
      const handed = []
      const c = md.corpusFromText(TITLED)
      const mine = {
        description: 'are not in the skipped page',
        test: (m) => {
          handed.push(m.doc.relPath)
          return m.doc.relPath !== 'docs/skip.md'
        },
      }
      return answered(() => {
        const t = tokens(md)
        const selected = md
          .mentions(c, { pattern: REC })
          .that()
          .satisfy(md.areLinked())
          .and()
          .satisfy(mine)
          .select({ label: 'mention', identify: (m) => ({ name: m.text }) }).elements
        return selected.map((m) => [
          m.doc.relPath,
          m.line,
          m.text,
          t.title.test(m),
          md.areInTitleLinks().test(m),
          t.prefixed.test(m),
          t.received.test(m),
          t.deeper.test(m),
          t.title.test(m),
          t.received.test(m),
        ])
      }, handed)
    },

    /** Finding 5939: one token asked of the elements of two selections, alternately. */
    'token-test-of-the-mentions-of-two-selections': ({ md }) => {
      const c = md.corpusFromText(TITLED)
      return answered(() => {
        const title = md.areInTitleLinks()
        const pick = (b) => b.select({ label: 'mention', identify: (m) => ({ name: m.text }) }).elements
        const linked = pick(md.mentions(c, { pattern: REC }).that().satisfy(md.areLinked()))
        const all = pick(md.mentions(c, { pattern: REC }).that().satisfy(md.not(md.areInTitleLinks())))
        return Array.from({ length: Math.max(linked.length, all.length) }, (_, i) => [
          linked[i] === undefined ? null : title.test(linked[i]),
          all[i] === undefined ? null : title.test(all[i]),
        ])
      })
    },

    /**
     * Finding 5996: the mentions of a pattern whose class names `[`, and of one whose negated
     * class takes letters past ASCII (a run of text that is not a separator, as an adopter
     * writes a path), in a document of Danish prose.
     */
    'mentions-of-a-bracket-in-a-class-and-a-negated-class-past-ascii': ({ md }) => {
      const c = md.corpusFromText({
        'docs/a.md':
          '# A\n\nSee x[c] and [b] here, ab øb.\n\nSå æøkom/åb. og ﬁkom/x, nothing\u00a0kom/x\u00a0here.\n\n- aøøc `kom/ø` [kom/å](b.md)\n',
        'docs/b.md': '# B\n',
      })
      return answered(() => {
        const pick = (pattern) =>
          md
            .mentions(c, { pattern })
            .select({ label: 'mention', identify: (m) => ({ name: m.text }) })
            .elements.map((m) => [m.doc.relPath, m.line, m.text, m.inCode === true, m.link !== undefined])
        return [
          pick(/[a[b]c]/g),
          pick(/[^\s,;()[\]{}<>"'!?*]*kom\/[^\s,;()[\]{}<>"'!?*]*[^\s.,;:()[\]{}<>"'!?*]/g),
          pick(/[^a]{2}c/g),
          pick(/[^a]b/g),
        ]
      })
    },

    /** Finding 5940: `inSections(p)` asked of an element the caller made on each line of each document. */
    'inSections-test-of-each-line-of-each-document': ({ md }) => {
      const c = md.corpusFromText(TITLED)
      return answered(() => {
        const t = tokens(md)
        return c.documents().map((doc) => [doc.relPath, linesOf(doc).map((line) => [t.received.test({ doc, line }), t.deeper.test({ doc, line })])])
      })
    },

    /** Finding 5940: the same, of a copy the caller made of each document with a `file` of its own. */
    'inSections-test-of-each-line-of-a-copy-with-its-own-file': ({ md }) => {
      const c = md.corpusFromText(TITLED)
      return answered(() => {
        const t = tokens(md)
        return c.documents().map((d) => {
          const doc = { ...d, file: `/elsewhere/${d.relPath}` }
          return [doc.relPath, linesOf(doc).map((line) => [t.received.test({ doc, line }), t.deeper.test({ line, doc })])]
        })
      })
    },

    /**
     * Finding 5949: `collectTaskItems` asked again of one tree with the same options, its first
     * answer changed by the caller between, and with other marks; and `resolveFieldValue` of a
     * document whose code and front matter set lines aside, asked again.
     */
    'collectTaskItems-and-resolveFieldValue-asked-again-of-one-document': ({ md }) => {
      const c = md.corpusFromText({
        ...TITLED,
        'docs/fenced.md': '---\nState: front\n---\n# F\n\n```\n**State:** Fenced\n- [ ] in code\n```\n\n    **State:** Indented\n\n**State:** Open\n\n- [~] tilde\n- [ ] open\n',
      })
      return answered(() =>
        c.documents().map((d) => {
          const first = md.collectTaskItems(d.root, { source: d.text })
          const before = JSON.stringify(first)
          first.push({ mine: true })
          if (first[0] !== undefined) first[0].text = 'changed'
          return [
            d.relPath,
            before,
            md.collectTaskItems(d.root, { source: d.text }),
            md.collectTaskItems(d.root, { source: d.text, marks: { '~': 'unjudged' } }),
            md.collectTaskItems(d.root, { source: d.text }),
            md.resolveFieldValue(d, { label: 'State', forms: ['bold'] }),
            md.resolveFieldValue(d, { label: 'State', forms: ['bold', 'plain'] }),
            md.resolveFieldValue(d, { label: 'State', forms: ['bold'] }),
          ]
        }),
      )
    },

    /** Finding 5940: `resolveFieldValue` of a copy the caller made of each document, with its own `file` and with the document's. */
    'resolveFieldValue-of-a-copy-of-each-document': ({ md }) => {
      const c = md.corpusFromText(TITLED, { frozen: ['docs/skip.md'] })
      return answered(() =>
        c.documents().map((d) => [
          d.relPath,
          md.resolveFieldValue({ ...d, file: `/elsewhere/${d.relPath}` }, { label: 'State', forms: ['bold'] }),
          md.resolveFieldValue({ ...d }, { label: 'State', forms: ['bold'] }),
          md.resolveFieldValue({ ...d, file: 'r.md' }, { label: 'State', forms: ['bold'], region: 'header' }),
        ]),
      )
    },
  }
}

/**
 * Finding 6077: an ordered item holding a code fence that is never closed, then a bullet at the
 * item's indent or less, panicked eess-md-native's parser, and every later call of the process
 * failed. Each the live-pointer rule over one such document (stock reads the bullet as inside the
 * fence, eess bug 0289, and examines no pointer), then over a plain one after them, whose pointer
 * does not resolve.
 */
function unclosedFenceScenarios() {
  const live = (md, text) =>
    hostRule(
      md,
      { 'docs/a.md': text },
      [],
      [{ name: 'pointers', args: [{ corpus: 'c' }] }, { name: 'that', args: [] }, { name: 'areLive', args: [] }, { name: 'should', args: [] }, { name: 'resolve', args: [] }],
      (c) => md.pointers(c).that().areLive().should().resolve(),
    )
  return {
    'pointers-unclosed-fence-in-an-ordered-step-then-a-bullet': ({ md }) => live(md, '1. Run:\n   ```sh\n   npm test\n- see `missing.ts:1`\n'),
    'pointers-unclosed-fence-opening-an-ordered-item-then-an-indented-bullet': ({ md }) => live(md, '1. ```\n  - see `missing.ts:1`\n'),
    'pointers-unclosed-fence-opening-an-ordered-item-then-a-bullet-of-backticks': ({ md }) => live(md, '1. ```\n  - ````a`b `missing.ts:1`\n'),
    'pointers-after-the-unclosed-fences': ({ md }) => live(md, 'see `missing.ts:1`\n'),
    // Variants of the shape the fuzzing around finding 6077 found read otherwise natively (finding
    // 6084): a tab after the list marker, and a fence in such an item.
    'pointers-tab-after-the-marker-fence-then-a-nested-bullet': ({ md }) => live(md, '-\t```\n      a\n    b\n    ~~~~~\n  - see `missing.ts:1`\n'),
    'sections-tab-after-the-marker-fence-then-a-heading': ({ md }) =>
      hostRule(
        md,
        { 'docs/a.md': '-\tRun:\n  ````\n# x\n' },
        [],
        [{ name: 'docs', args: [{ corpus: 'c' }] }, { name: 'should', args: [] }, { name: 'haveSection', args: ['x'] }],
        (c) => md.docs(c).should().haveSection('x'),
      ),
  }
}

/** A built eess-md package (its folder) as the scenarios take it: its entry and its `adr` rules, as its exports name them. */
export async function packageAt(dir) {
  const exports = JSON.parse(readFileSync(path.join(dir, 'package.json'), 'utf8')).exports
  const load = (sub) => import(pathToFileURL(path.join(dir, exports[sub].import)).href)
  // eess-gherkin beside it, for the findings both dialects' builders make alike (finding 5474).
  const gherkinDir = path.join(dir, '..', 'gherkin')
  const gherkinExports = JSON.parse(readFileSync(path.join(gherkinDir, 'package.json'), 'utf8')).exports
  const gherkin = await import(pathToFileURL(path.join(gherkinDir, gherkinExports['.'].import)).href)
  // eess's core beside it, for what a caller takes from it (`withBaseline`, `DiffFilter`, the
  // formatters: findings 5873 and 5875).
  const coreDir = path.join(dir, '..', 'core')
  const coreExports = JSON.parse(readFileSync(path.join(coreDir, 'package.json'), 'utf8')).exports
  const core = await import(pathToFileURL(path.join(coreDir, coreExports['.'].import)).href)
  // Its internal entry, for the run's notice of its comment suppressions (finding 5887).
  const coreInternal = await import(pathToFileURL(path.join(coreDir, coreExports['./internal'].import)).href)
  return { md: await load('.'), adr: await load('./rules/adr'), gherkin, core, coreInternal }
}

/**
 * Every scenario's answer, in the order of `scenarios`, with the clone's folder written `<EESS>`.
 * Run in `/`: every corpus is made of texts, and a report's paths are written relative to the
 * working directory, which would otherwise climb as many folders as the clone is deep.
 */
export async function answersOf(pkg, eess) {
  const out = {}
  const cwd = process.cwd()
  process.chdir('/')
  try {
    for (const [name, scenario] of Object.entries(scenarios)) {
      out[name] = JSON.parse(JSON.stringify(await scenario(pkg)).replaceAll(eess, '<EESS>'))
    }
  } finally {
    process.chdir(cwd)
  }
  return out
}
