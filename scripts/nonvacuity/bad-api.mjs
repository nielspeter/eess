#!/usr/bin/env node
/**
 * Non-vacuity for `check:api` (plan 0686, task 76): each way the gate can fail, planted in the texts it
 * reads (`apiFindings`'s overlay), with no file of the tree touched, and reported by its rule id and
 * what it says.
 *
 * - a builder method, in TypeScript, that no description holds; a description edited by hand; one that is
 *   not there;
 * - what the extractor cannot read: a builder class with its `nativeSteps()` taken out, a call recorded
 *   under a name no export carries, and a parameter whose type none of eess's words says;
 * - what it once passed over with no word (the architecture review of tasks 75 to 78), each form in one
 *   row and each asked for: a builder written in another form than a class of methods, and a type
 *   whose word would say less than it does;
 * - a step whose kind the source does not say, past the number pinned;
 * - a type of the API no entry point exports, so an author has no name for it, and an exception that is stale: to
 *   that, or to what a function of the author's is said to answer;
 * - a method of a generated builder edited by hand;
 * - a doc no Python author reads: one that is missing, that keeps what only TypeScript writes or the number of a
 *   record, or that names what Python does not have;
 * - a record of what the engine hands a caller's function: a field it sends that the description lacks, one it
 *   does not send, one of another type, one said to be the host's, a whole record; an engine that says nothing; and
 *   an element that is given to a function and described nowhere, a list of those that names one too many, and one whose
 *   task is not there;
 * - a dialect a host has no builders for with no record saying when, a record of one it has, and a record
 *   that is not there, is closed, or does not say it.
 *
 * Run one scenario by name (`node bad-api.mjs api/builder-method-undescribed`) or all.
 *
 * Exit codes (consumed by scripts/check-nonvacuity.mjs):
 *   1 = every chosen scenario was red as expected — OK
 *   0 = a scenario stayed green, or was red for another reason — the check is vacuous
 *   2 = unexpected THROW only, never a behavioural result
 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { HELD_BY, KINDLESS, NOT_YET, UNDESCRIBED, apiFindings } from '../check-api.mjs'
import { ROOT } from '../api/recorders.mjs'

const NAME = 'bad-api'
const DOCS = 'packages/md/src/builders/docs.ts'
const DESCRIPTION = 'native/api/eess-md.json'
const BUILDER = 'packages/py/src/eess_py/_builder.py'
const PY = 'native/api/eess-py.json'
const SENT = 'native/crates/eess-py-native/steps.json'
const CROSS = 'native/api/eess-crossvalidate.json'
const { file: HELD, test: HELD_TEST, holds: HOLDS } = HELD_BY.get('eess-md')
const { file: GHERKIN_HELD, test: GHERKIN_TEST } = HELD_BY.get('eess-gherkin')
const INDEX = 'packages/md/src/index.ts'
const GLUE = 'packages/crossvalidate/src/native/glue.ts'
const PARSE = 'packages/md/src/model/code-block-parse.ts'
const TS_INDEX = 'packages/ts/src/index.ts'
const ORPHANS = 'packages/ts/src/core/orphan-exclusions.ts'
const PLAN = 'work/plans/1062-eess-py-after-its-first-release.md'
/** An open plan that has built its task, planted: no plan that is open has one of `PLAN`'s shape since plan 0686 closed. */
const BUILT = 'work/plans/9998-planted-open.md'
const built = new Map([[join(ROOT, BUILT), '# Plan 9998: planted\n\n| # | task |\n| --- | --- |\n| 75 | planted |\n\n## Progress\n\n- [x] Task 75: planted.\n']])
const CLOSED = 'work/plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md'
/** Where a member is planted: before `DocsRuleBuilder.haveTable()`. */
const MEMBER = '  /** Assert each matched document contains'

/** The overlay that holds `file` with each `from` written as its `to`; a pattern that matches nothing is no defect. */
function edited(file, ...edits) {
  const path = join(ROOT, file)
  let text = readFileSync(path, 'utf8')
  for (let i = 0; i < edits.length; i += 2) {
    const [from, to] = [edits[i], edits[i + 1]]
    if (text.split(from).length !== 2) throw new Error(`${NAME}: ${file} does not hold ${from} once`)
    text = text.replace(from, () => to)
  }
  return new Map([[path, text]])
}

/** The overlay that holds the JSON of `file` as `change` leaves it. */
function rewritten(file, change) {
  const value = JSON.parse(readFileSync(join(ROOT, file), 'utf8'))
  change(value)
  return new Map([[join(ROOT, file), JSON.stringify(value)]])
}

/** The overlay that holds `docs.ts` with members planted in `DocsRuleBuilder`, and declarations after it. */
function planted(members, declarations = []) {
  const all = typeof members === 'string' ? [[members]] : members
  return edited(
    DOCS,
    MEMBER,
    `${all.map(([m]) => `${m}\n\n`).join('')}${MEMBER}`,
    'nativeSteps(DocsRuleBuilder)',
    `nativeSteps(DocsRuleBuilder)\n${declarations.map(([d]) => `${d}\n`).join('')}`,
  )
}

/** Overlays as one, each of another file. */
const together = (...overlays) => new Map(overlays.flatMap((o) => [...o]))

/** What the extractor once passed over with no word: what is planted, and a word of what it is told. */
const OTHER_FORMS = {
  members: [
    [
      '  readonly plantedArrow = (_n: string): this => this.copy()',
      "DocsRuleBuilder's plantedArrow is public and no method",
    ],
    [
      '  get plantedGetter(): this {\n    return this.copy()\n  }',
      "DocsRuleBuilder's plantedGetter is public and no method",
    ],
    [
      '  plantedUnknown(_n: string): unknown {\n    return this.copy()\n  }',
      'DocsRuleBuilder.plantedUnknown() says nothing of what it returns',
    ],
  ],
  classes: [
    [
      'export const PlantedExpression = class extends CorpusRuleBuilder<MdDocument> {\n  planted(): this {\n    return this.copy()\n  }\n}',
      'a class written as an expression extends a step class',
    ],
    [
      'export class PlantedOfArrows extends CorpusRuleBuilder<MdDocument> {\n  readonly planted = (): this => this.copy()\n}',
      'PlantedOfArrows extends a step class and is not declared one',
    ],
  ],
}

/** Each type a word would say less than: a parameter of it, and a word of what it is told. */
const SAYS_LESS = [
  ['_range: readonly [string, number]', 'readonly [string, number] (a list of several types, by place)'],
  ['...range: [string, number]', 'a rest parameter is no list of one type'],
  ['_depth: 1 | 2 | 3', '1 (one of some numbers)'],
  ['_e: PlantedEnum', 'PlantedEnum.One (one of some numbers)'],
  ['_make: new (n: string) => Date', 'new (n: string) => Date (a constructor)'],
  ['_f: { (d: string): boolean; (d: number, e: RegExp): boolean }', '(a function of several signatures)'],
  ['_o: { known: string; [other: string]: string | number }', '(names of its own beside any other)'],
  ['_m: ReadonlyMap<number, string>', 'ReadonlyMap<number, string> (a map by no text)'],
  ['{ depth, name }: { depth: number; name: string }', 'a parameter is taken apart where it is declared'],
]

/** Each doc a description may give that no Python author reads: `DocsRuleBuilder.planted…()`'s, and a word of what is told. */
const DOCS_REFUSED = [
  [undefined, 'has no doc'],
  ['A document has a title. Plan 0503 decided it.', 'says "Plan 0503"'],
  ['A document has a title. ADR-021 decided it.', 'says "ADR-021"'],
  ["With `label: 'Status'` a document has a title.", `says "\`label: '"`],
  ['A document has a title, of `new Map(titles)`.', 'says "`new Map(titles)`"'],
  ['A document has a title, a `string | number`.', 'says "`string | number`"'],
  ['A document has a title where `x === y || !z`.', 'says "`x === y || !z`"'],
  ['A document has a title.\n\nSee `ctx.get(role)`.', 'names `ctx`, which Python does not have'],
  ['A document has a title, as `plantedRoots` finds it.', 'says "plantedRoots"'],
  ['A document has a title, as `presentExternalRoots()` finds it.', 'names `present_external_roots`, which'],
]

/** eess-md's description with a step for each of `docs`, before `DocsRuleBuilder.haveTitle()`. */
function described(docs) {
  const path = join(ROOT, DESCRIPTION)
  const api = JSON.parse(readFileSync(path, 'utf8'))
  const { methods } = api.classes.find((c) => c.name === 'DocsRuleBuilder')
  const at = methods.findIndex((m) => m.name === 'haveTitle')
  const [like] = methods.slice(at)
  methods.splice(at, 0, ...docs.map((doc, i) => ({ ...like, name: `planted${'ABCDEFGHIJKL'[i]}`, doc })))
  return new Map([[path, JSON.stringify(api)]])
}

/**
 * Each scenario: what is planted, and each finding it must give (`[rule id, a word of its message]`);
 * `notYet` and `undescribed`, in place of the gate's own.
 */
const SCENARIOS = {
  'api/builder-method-undescribed': () => ({
    overlay: planted('  havePlanted(_name: string): this {\n    return this.copy()\n  }'),
    gives: [
      ['api/description-differs', `DocsRuleBuilder.havePlanted() is in the TypeScript and not in ${DESCRIPTION}`],
    ],
  }),
  'api/step-without-a-kind': () => ({
    overlay: planted('  havePlanted(_name: string): this {\n    return this.copy()\n  }'),
    gives: [
      ['api/steps-without-a-kind', `${String(KINDLESS + 1)} steps have no kind, and ${String(KINDLESS)} is the number pinned`],
    ],
  }),
  'api/description-edited': () => ({
    overlay: edited(DESCRIPTION, '"name": "haveTitle",\n     "doc": "Dual-use', '"name": "haveTitle",\n     "doc": "Edited'),
    gives: [['api/description-differs', `DocsRuleBuilder.haveTitle() is not as ${DESCRIPTION} describes it`]],
  }),
  'api/description-missing': () => ({
    overlay: new Map([[join(ROOT, DESCRIPTION), null]]),
    gives: [['api/description-differs', 'eess-md has no description']],
  }),
  'api/step-class-unrecorded': () => ({
    overlay: edited(DOCS, 'nativeSteps(DocsRuleBuilder)', ''),
    gives: [['api/not-read', 'DocsRuleBuilder extends a step class and is not declared one']],
  }),
  'api/recorded-and-not-exported': () => ({
    overlay: edited(DOCS, 'nativeSteps(DocsRuleBuilder)', "nativeSteps(DocsRuleBuilder)\nexport function planted(): unknown {\n  return nativeCalled('planted', '@nielspeter/eess-md', [], () => ({}))\n}\nimport { nativeCalled } from '@nielspeter/eess/internal'\n"),
    gives: [['api/not-read', 'planted is recorded here and no export of eess-md carries it']],
  }),
  'api/builder-in-another-form': () => ({
    overlay: together(
      planted(OTHER_FORMS.members, OTHER_FORMS.classes),
      edited(INDEX, "export { DocsRuleBuilder } from './builders/docs.js'", "export { DocsRuleBuilder } from './builders/docs.js'\nexport * as planted from './builders/docs.js'"),
      edited(GLUE, "    { op: 'call', function: fn, args: plan },", '    plantedRequest,', '  const { answer, thrown } = nativeAskWithHost(', "  const plantedRequest = { op: 'call', function: fn, args: plan }\n  const { answer, thrown } = nativeAskWithHost("),
    ),
    gives: [
      ...[...OTHER_FORMS.members, ...OTHER_FORMS.classes].map(([, says]) => ['api/not-read', says]),
      ['api/not-read', '. exports the namespace planted, whose members no description holds'],
      ['api/not-read', 'what is recorded here has no name that can be read'],
    ],
  }),
  'api/type-without-a-word': () => ({
    overlay: planted('  havePlanted(_when: Date): this {\n    return this.copy()\n  }'),
    gives: [['api/not-read', 'no word of the vocabulary for Date:']],
  }),
  'api/word-that-says-less': () => ({
    overlay: planted(
      SAYS_LESS.map(([param], i) => [`  planted${String(i)}(${param}): this {\n    return this.copy()\n  }`]),
      [['export enum PlantedEnum {\n  One,\n  Two,\n}']],
    ),
    gives: SAYS_LESS.map(([, says]) => ['api/not-read', says]),
  }),
  'api/type-without-a-name': () => ({
    overlay: planted('  havePlanted(_p: Planted): this {\n    return this.copy()\n  }', [['interface Planted {\n  readonly depth?: number\n}']]),
    gives: [['api/not-read', 'Planted is a type of the API and no entry point exports it']],
  }),
  'api/asked-of-what-is-not-described': () => ({
    overlay: edited(DOCS, "refusedAtCall(this, 'haveSection', ", "refusedAtCall(this, 'haveSections', ", "refusedAtCall(this, 'haveField', ", 'refusedAtCall(this, `${"have"}Field`, '),
    gives: [
      ['api/not-read', 'DocsRuleBuilder.haveSections is asked of the engine here, and the description of eess-md has none'],
      ['api/not-read', 'what the engine is asked of here cannot be read'],
    ],
  }),
  'api/exception-stale': () => ({
    overlay: together(
      edited(TS_INDEX, "export type { OrphanExclusion } from './core/orphan-exclusions.js'", "export type { OrphanExclusion, OrphanExclusionOptions } from './core/orphan-exclusions.js'"),
      edited(ORPHANS, 'interface OrphanExclusionOptions {', 'export interface OrphanExclusionOptions {'),
      edited(PARSE, '  ): readonly unknown[] | PromiseLike<readonly unknown[]>', '  ): readonly CodeBlockVerdict[] | PromiseLike<readonly CodeBlockVerdict[]>'),
    ),
    gives: [
      ['api/not-read', 'NOT_EXPORTED names OrphanExclusionOptions, which an entry point exports now'],
      ['api/not-read', 'MEANT says what CodeBlockParser.parse() answers, and its declaration does'],
    ],
  }),
  'api/doc-no-python-author-reads': () => ({
    overlay: described(DOCS_REFUSED.map(([doc]) => doc)),
    gives: DOCS_REFUSED.map(([, says], i) => ['api/builder-differs', `DocsRuleBuilder.planted${'ABCDEFGHIJKL'[i]} ${says}`]),
  }),
  'api/generated-method-edited': () => ({
    overlay: edited(BUILDER, 'return self._step("areMethods")', 'return self._step("areAsync")'),
    gives: [['api/builder-differs', `${BUILDER} is not what its description gives`]],
  }),
  'api/element-differs': () => ({
    overlay: rewritten(PY, (api) => {
      const [made, held] = api.elements
      const field = (name) => made.fields.find((f) => f.name === name)
      made.fields = made.fields.filter((f) => f.name !== 'inClass')
      made.fields.push({ name: 'planted', type: { is: 'text' } }, { name: 'node', type: { untyped: 'planted' }, host: 'python' })
      field('line').type = { is: 'text' }
      delete field('returns').optional
      field('path').host = 'python'
      made.subject = 'modules'
      held.name = 'Planted'
    }),
    gives: [
      `the engine sends Function.inClass, and ${PY} lacks it`,
      `${PY} has Function.planted, which the engine does not send`,
      'Function.line is {"optional":false,"type":{"is":"number"}} as the engine sends it',
      'Function.returns is {"optional":true,"type":{"is":"text"}} as the engine sends it',
      `the engine sends Function.path, which ${PY} says python's runtime makes`,
      'Function is {"of":"functions"} as the engine sends it',
      `the engine sends Parameter, and ${PY} lacks it`,
      `${PY} has Planted, which the engine does not send`,
    ].map((says) => ['api/element-differs', says]),
    // A field its host makes is not asked of the engine.
    not: 'Function.node',
  }),
  'api/elements-the-engine-does-not-say': () => ({
    // eess-py's engine says them in a table; the dialects read from TypeScript's interfaces are held by a named test.
    overlay: together(
      rewritten(SENT, (table) => delete table.elements),
      rewritten(CROSS, (api) => (api.elements = [])),
      rewritten(DESCRIPTION, (api) => {
        api.elements.push({ name: 'PlantedRecord', doc: 'Planted.', fields: [{ name: 'at', doc: 'Where.', type: { is: 'number' } }] })
      }),
      edited(GHERKIN_HELD, `def ${GHERKIN_TEST}(`, 'def test_planted('),
    ),
    gives: [
      ['api/element-differs', `${SENT} does not say what the engine sends`],
      ['api/element-differs', "nothing says what eess-crossvalidate's sends"],
      ['api/element-differs', `${GHERKIN_HELD} has no test ${GHERKIN_TEST} that holds it to the engine`],
      ['api/element-differs', `describes PlantedRecord, and ${HELD} does not name it: no test asks the engine about it`],
    ],
  }),
  // A test that is there, names every record, and compares nothing (the review of pull request 453, S2): its comparing
  // line taken out, and a record left out as sent to no host by one edit of the test's own list.
  'api/element-held-by-a-test-that-holds-nothing': () => [
    {
      overlay: edited(HELD, HOLDS, 'pass'),
      gives: [
        ['api/element-differs', `${HELD_TEST} does not compare what the engine sends with ${DESCRIPTION} any more`],
      ],
    },
    {
      overlay: edited(HELD, 'NEVER_SENT = {"ParsedCodeBlock", "ParsedCodeBlockVerdict"}', 'NEVER_SENT = {"ParsedCodeBlock", "ParsedCodeBlockVerdict", "MdLink"}'),
      gives: [
        ['api/element-differs', 'leaves MdLink, ParsedCodeBlock, ParsedCodeBlockVerdict out as sent to no host'],
      ],
    },
  ],
  'api/element-not-described': () => ({
    overlay: rewritten(DESCRIPTION, (api) => {
      api.elements = api.elements.filter((e) => e.name !== 'MdLink')
    }),
    undescribed: { plan: PLAN, task: 9999, elements: [...UNDESCRIBED.elements, 'eess-py Function'] },
    gives: [
      "eess-md MdLink: a caller's function is given one, and no description says what it holds",
      'UNDESCRIBED names eess-py Function, which is described now',
      `${PLAN} has no task 9999`,
    ].map((says) => ['api/element-not-described', says]),
  }),
  // A field of an element that no record of data says: several types, and a list whose items may be none (plan 0686, task 83).
  'api/element-field-without-a-word': () => ({
    overlay: edited(
      'packages/md/src/model/document.ts',
      '  readonly lang: string | null',
      '  readonly lang: string | null\n  readonly planted: string | number\n  readonly sparse: readonly (string | null)[]',
    ),
    gives: [
      ['api/not-read', 'MdCodeBlock.planted: a value of several types, which no record says'],
      ['api/not-read', 'MdCodeBlock.sparse: a list or a map of values that may be none, which no record says'],
    ],
  }),
  'api/host-without-a-dialect': () => ({
    notYet: new Map([...NOT_YET].filter(([key]) => key !== 'Python eess-ts')),
    gives: [['api/host-without-a-dialect', 'Python eess-ts: the host has no generated builders']],
  }),
  'api/not-yet-stale': () => ({
    notYet: new Map([...NOT_YET, ['Python eess-py', { plan: PLAN, task: 82 }]]),
    gives: [['api/not-yet-stale', 'NOT_YET names Python eess-py, which is there now']],
  }),
  // Each a case of its own: a host whose dialect is there now is stale, and where it is planned is not asked.
  'api/not-yet-without-a-home': () =>
    [
      [{ plan: 'work/plans/9999-planted.md', task: 1 }, 'work/plans/9999-planted.md is not there'],
      [{ plan: CLOSED, task: 1 }, `${CLOSED} is closed`],
      [{ plan: PLAN, task: 9999 }, `${PLAN} has no task 9999`],
      [{ plan: BUILT, task: 75 }, `${BUILT} has built its task 75`, built],
      [{ plan: PLAN, outOfScope: '**Planted.**' }, `${PLAN}, "Out of scope", does not say **Planted.**`],
    ].map(([home, why, overlay]) => ({
      overlay,
      notYet: new Map([...NOT_YET, ['Python eess-ts', home]]),
      gives: [['api/not-yet-without-a-home', `NOT_YET says where Python eess-ts is planned, and ${why}`]],
    })),
}

const chosen = process.argv.length > 2 ? process.argv.slice(2) : Object.keys(SCENARIOS)
try {
  for (const id of chosen) {
    if (!Object.hasOwn(SCENARIOS, id)) throw new Error(`no scenario ${id}`)
    const cases = [SCENARIOS[id]()].flat()
    const asked = []
    for (const { overlay, gives, notYet, undescribed, not } of cases) {
      const { findings } = apiFindings(overlay, notYet, undescribed)
      if (not && findings.some((f) => f.message.includes(not))) {
        console.error(`${NAME}: ${id} reported ${not}, which is right as it is: ${JSON.stringify(findings)}`)
        process.exit(0)
      }
      asked.push([gives, findings])
      for (const [ruleId, says] of gives) {
        const found = findings.find((f) => f.ruleId === ruleId && f.message.includes(says))
        if (!found) {
          console.error(`${NAME}: ${id} stayed green, or was red for another reason than "${says}": ${JSON.stringify(findings)}`)
          process.exit(0)
        }
        if (!found.file || !found.suggestion) {
          console.error(`${NAME}: ${id} names no file or no fix`)
          process.exit(0)
        }
      }
    }
    const [gives, findings] = [0, 1].map((of) => asked.flatMap((each) => each[of]))
    console.error(`${NAME}: ${id} reported (${String(gives.length)} of ${String(findings.length)} finding(s) asked for): ${gives[0][1]}`)
  }
} catch (error) {
  console.error(`${NAME}: unexpected: ${error instanceof Error ? error.stack : String(error)}`)
  process.exit(2)
}
process.exit(1)
