// What `check:api` cannot see by comparing the extractor with itself (plan 0686, tasks 75 and 76): the
// extractor's own words are the kernel's, and every recorded plan is one the descriptions let an author
// write, each name described and each argument of its parameter's words. The gate itself is
// `scripts/check-api.mjs`; its defects are shown red by `scripts/nonvacuity/bad-api.mjs`.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { generated, snake } from './emit-python.mjs'
import { SHARED_KINDS } from './extract.mjs'
import { elementClasses } from './python-elements.mjs'
import { Descriptions, isOutside, unwritten } from './plan-values.mjs'
import { WRITTEN_BY_HAND } from './vocabulary.mjs'
import { PACKAGES, ROOT } from './recorders.mjs'

const json = (file) => JSON.parse(readFileSync(join(ROOT, file), 'utf8'))

test("a description's names in Python's spelling", () => {
  assert.equal(snake('doNotResideIn'), 'do_not_reside_in')
  assert.equal(snake('haveAReason'), 'have_a_reason')
  assert.equal(snake('exceptHandlers'), 'except_handlers')
  assert.equal(snake('and'), 'and_')
  assert.equal(snake('expectNonEmpty'), 'expect_non_empty')
})

/** What the emitter writes of a description with `change` made in it: every file it generates. */
function written(dialect, change) {
  const file = `native/api/${dialect}.json`
  const api = json(file)
  change(api)
  return generated((at) =>
    at === file ? JSON.stringify(api) : readFileSync(join(ROOT, at), 'utf8'),
  )
}

/** What the emitter says of a description with `change` made in it; nothing where it writes the builders. */
function refusal(dialect, change) {
  try {
    written(dialect, change)
  } catch (error) {
    return error.message
  }
  return undefined
}

test('what has no place in Python, and what is said of nothing, stops the emitter', () => {
  const docs = ({ classes }) => classes.find((c) => c.name === 'DocsRuleBuilder')
  const step = (api, name) => docs(api).methods.find((m) => m.name === name)
  assert.equal(
    refusal('eess-md', () => {}),
    undefined,
  )
  assert.match(
    refusal('eess-md', (md) => delete step(md, 'haveTitle').kind),
    /DocsRuleBuilder\.haveTitle has no kind, so no place in Python/,
  )
  assert.match(
    refusal('eess-md', (md) => {
      const parser = md.options.find((o) => o.name === 'CodeBlockParser')
      const { params } = parser.fields.find((f) => f.name === 'parse').type.function
      params.at(-1).type.options.find((o) => o.name === 'signal').name = 'plantedSignal'
    }),
    /has plantedSignal, of a type of JavaScript's, and NO_PARAMETER does not name it/,
  )
  assert.match(
    refusal('eess-md', (md) => {
      docs(md).methods = docs(md).methods.filter((m) => m.name !== 'agreeWithFolder')
    }),
    /has words for what no builder shows: .*AgreeWithFolderOptions\.groups/,
  )
  assert.match(
    refusal('kernel', (kernel) => {
      kernel.functions = kernel.functions.filter((f) => f.name !== 'globNode')
    }),
    /python-layout\.mjs leaves out what no description has: globNode/,
  )
})

test('a described element of a dialect laid out for Python is its record in the builder', () => {
  // A field more on eess-md's own document: one that may be left out, and one only TypeScript has.
  const described = (doc) => (md) => {
    const document = md.elements.find((e) => e.name === 'MdDocument')
    document.fields.push(
      { name: 'firstTitle', doc, type: { is: 'text' }, optional: true },
      { name: 'links', doc: 'Its links.', type: { list: { element: { name: 'MdLink' } } } },
      { name: 'tree', doc: 'Its tree.', type: { is: 'anything' }, host: 'typescript' },
    )
  }
  const builder = written('eess-md', described('Its title, beside `relPath`.')).find(({ target }) =>
    target.endsWith('eess_md/_builder.py'),
  )
  assert.match(
    builder.text,
    /\nfrom dataclasses import dataclass\nfrom typing import Any, [^]*\n@dataclass\([^)]*\)\nclass MdDocument:\n[^]*    rel_path: str\n[^]*    first_title: str \| None\n    """Its title, beside `rel_path`\."""\n    links: tuple\[MdLink, \.\.\.\]\n/,
  )
  // Read off what the engine sent: a field that may be left out is `None` then, and a list of records a tuple of them.
  assert.match(
    builder.text,
    /first_title=sent\.get\("firstTitle"\),\n +links=tuple\(MdLink\._of\(one\) for one in sent\["links"\]\),\n/,
  )
  assert.match(
    builder.text,
    /block_path=None if \(there := sent\.get\("blockPath"\)\) is None else tuple\(MdLinkBlock\._of\(one\) for one in there\),\n/,
  )
  // What only TypeScript has is no field of Python's record, and a doc of a record is held to what every doc is.
  assert.doesNotMatch(builder.text, /\btree\b[^\n]*\n    """Its tree/)
  assert.match(
    refusal('eess-md', described('Its title ([bug 0497](https://x)).')),
    /MdDocument\.firstTitle/,
  )
})

test("an element's class is its record where it is described, and an empty one where it is only named", () => {
  const given = (element) => ({
    params: [{ name: 'fn', type: { function: { params: [{ type: { element } }] } } }],
  })
  const api = {
    functions: [
      given({ name: 'Zebra' }),
      given({ name: 'Unsaid' }),
      given({ name: 'Other', dialect: 'eess-md' }),
      given({ name: 'Root', package: 'mdast' }),
    ],
    elements: [
      {
        name: 'Zebra',
        doc: 'One.',
        fields: [{ name: 'isOld', type: { is: 'flag' }, optional: true }],
      },
    ],
  }
  const how = { snake, typeOf: () => 'bool', docstring: (doc) => (doc ? `    """${doc}"""\n` : '') }
  const [zebra, unsaid, ...others] = elementClasses(api, how)
  assert.deepEqual([zebra.name, unsaid.name, others], ['Zebra', 'Unsaid', []])
  assert.match(
    zebra.text,
    /^@dataclass\(frozen=True.*\nclass Zebra:\n[^]*    is_old: bool \| None\n[^]*is_old=sent\["isOld"\],/,
  )
  assert.match(unsaid.text, /^class Unsaid:\n    """[^\n]*"""\n$/)
})

test('the steps every builder shares are the ones the kernel reads', () => {
  const source = readFileSync(
    join(ROOT, 'native/crates/eess-kernel-native/src/recorded_rule.rs'),
    'utf8',
  )
  const body = source.slice(source.indexOf('pub fn read_rule_steps'))
  const arms = body.slice(body.indexOf('match name {'), body.indexOf('other => rule.steps.push'))
  const read = [...arms.matchAll(/^\s*((?:"\w+"(?:\s*\|\s*)?)+)\s*=>/gm)].flatMap((m) =>
    [...m[1].matchAll(/"(\w+)"/g)].map((n) => n[1]),
  )
  assert.deepEqual(read.sort(), Object.keys(SHARED_KINDS).sort())
})

test('every class, option shape and record a description refers to is described', () => {
  const apis = new Map(
    readdirSync(join(ROOT, 'native/api'))
      .filter((f) => !f.endsWith('.schema.json'))
      .map((f) => json(`native/api/${f}`))
      .map((api) => [api.dialect, api]),
  )
  const missing = []
  let references = 0
  for (const [dialect, api] of apis) {
    const has = (list, name) => list.some((x) => x.name === name)
    const refer = (v) => {
      if (typeof v !== 'object' || v === null) return
      const classes = [...(v.class ? [v.class] : []), ...(v.methods ? (v.extends ?? []) : [])]
      for (const c of classes.filter((c) => c.described !== false)) {
        references++
        if (!has(apis.get(c.dialect ?? dialect)?.classes ?? [], c.name))
          missing.push(`${dialect}: the class ${c.name}`)
      }
      if (typeof v.options === 'string') {
        references++
        if (!has(api.options, v.options)) missing.push(`${dialect}: the option shape ${v.options}`)
      }
      // A record of another package's (mdast's `Root`) or another dialect's is not this description's to say.
      if (v.element && api.elements && !v.element.package && !v.element.dialect) {
        references++
        if (!has(api.elements, v.element.name))
          missing.push(`${dialect}: the record ${v.element.name}`)
      }
      for (const inner of Object.values(v)) refer(inner)
    }
    refer([api.classes, api.functions, api.options, api.elements ?? []])
    for (const { name, subject } of api.elements ?? [])
      if (subject && !api.subjects?.includes(subject))
        missing.push(`${dialect}: ${name}'s subject ${subject}`)
  }
  assert.ok(references > 100, `${references} references read`)
  assert.deepEqual(missing, [])
})

/** The recorded cases' files, eess-py's aside: its plans are held to its description by its own tests. */
function recordedFiles(folder = join(ROOT, 'native/conformance/cases')) {
  return readdirSync(folder, { withFileTypes: true }).flatMap((e) => {
    const path = join(folder, e.name)
    if (e.isDirectory()) return e.name.startsWith('py-') ? [] : recordedFiles(path)
    return e.name.endsWith('.json') ? [path] : []
  })
}

/** Every chain of steps a recorded value holds, at any depth, `{ chain, inside }`: `inside` another. */
function chainsIn(value) {
  const out = []
  const left = [[value, false]]
  while (left.length) {
    const [v, inside] = left.pop()
    if (typeof v !== 'object' || v === null) continue
    const isChain =
      Array.isArray(v.chain) &&
      v.chain.length > 0 &&
      v.chain.every((s) => typeof s?.name === 'string')
    if (isChain) out.push({ chain: v.chain, inside })
    for (const inner of Object.values(v)) left.push([inner, inside || isChain])
  }
  return out
}

const described = () =>
  new Descriptions(
    new Map(PACKAGES.map(([, dialect]) => [dialect, json(`native/api/${dialect}.json`)])),
  )

/** Every recorded plan a description is asked of, `{ chain, inside, file }`. */
function recordedPlans() {
  // What the native release took out (finding 6072), its recorded cases retired by name.
  const removed = json('native/conformance/cases/removed-api.json')
  const gone = new Set([...Object.keys(removed.aliases), ...Object.keys(removed.functions)])
  return recordedFiles().flatMap((file) =>
    chainsIn(JSON.parse(readFileSync(file, 'utf8')))
      .filter(({ chain }) => !isOutside(chain[0]) && !chain.some((s) => gone.has(s.name)))
      .map((found) => ({ ...found, file: file.slice(ROOT.length + 1) })),
  )
}

/** What a case records on purpose: a value the description's types do not have, refused at the call. */
const REFUSED = 'refused at the call, which is what the case records'
/** Every recorded chain a description does not let an author write, `<step>: <why>`, and why that is right. */
const NOT_AS_DESCRIBED = new Map([
  ['honestyAtClose(): options: marks: none of done, open, unjudged', REFUSED],
  ['taskItems(): options: marks: none of done, open, unjudged', REFUSED],
  ['parseCodeBlocks(): options: parser: canaries: no list', REFUSED],
  [
    'parseCodeBlocks(): options: language is not given',
    'an options object that throws when it is read',
  ],
  [
    'DocsRuleBuilder.agreeWithFolder(): options: direction: none of both, left-to-right, right-to-left',
    REFUSED,
  ],
  ['DocsRuleBuilder.that(): 1 arguments, of 0', 'an argument the step does not read'],
  ['fields(): options: region: none of header, nor no options', REFUSED],
  ['fields(): options: region: none of header, nor depth: no number', REFUSED],
  ['MentionRuleBuilder.beLinked(): options: fix: foreign: no pattern', REFUSED],
  ['MentionRuleBuilder.beLinked(): options: fix: foreign is not given', REFUSED],
  ['MentionRuleBuilder.beLinked(): options: fix: target is not given', REFUSED],
  ['MentionRuleBuilder.beLinked(): options: fix: key is not given', REFUSED],
  ['MentionRuleBuilder.beLinked(): options: fix: records is not given', REFUSED],
  ['SectionRuleBuilder.haveTable(): options: an option section, which it does not have', REFUSED],
  [
    'MentionRuleBuilder.satisfy(): custom: no Condition, nor an option test, which it does not have, nor no Predicate, nor an option docMembership, which it does not have',
    "a copy of a predicate eess made, with a member of eess's own",
  ],
  [
    'havePropertyNamed(): 2 arguments, of 1',
    "stock's export of this name was the condition, `conditionHavePropertyNamed` now",
  ],
  [
    'codeBlocks(): parsed: no ParsedCodeBlocks',
    'the parsed blocks written out by the case, not made by parseCodeBlocks()',
  ],
  ['generateBaseline(): violations: no list', 'a receipt, which is a list of violations'],
  [
    'silent(): reason is not given',
    "stock's `silent()` took none, and the native release requires one (ADR-028 clause 6)",
  ],
  [
    'collectViolations(): a query, given as a value',
    'its answer, handed to generateBaseline() by the case: two queries, and no rule',
  ],
  [
    'inDocuments()….test(): no step of what it makes',
    "a predicate's own method, called by the recorded test",
  ],
])

test('a recorded plan is one its description lets an author write', () => {
  const descriptions = described()
  const differs = new Map()
  const plans = recordedPlans()
  for (const { chain, inside, file } of plans)
    for (const { step, why } of unwritten(descriptions, chain, inside))
      differs.set(`${step}: ${why}`, file)
  assert.ok(
    plans.length > 13_000,
    `${plans.length} recorded plans read: the cases are not where this test reads them`,
  )
  assert.deepEqual(
    [...differs].filter(([what]) => !NOT_AS_DESCRIBED.has(what)),
    [],
  )
  assert.deepEqual(
    [...NOT_AS_DESCRIBED.keys()].filter((what) => !differs.has(what)),
    [],
    'stale',
  )
  assert.deepEqual(
    [...descriptions.byHand].sort(),
    [...WRITTEN_BY_HAND].filter(([, inAPlan]) => inAPlan).map(([name]) => name),
    'the types an author writes out',
  )
})

test('a role that stands nowhere in a plan, and a rest parameter said to be its list, are seen', () => {
  const plans = recordedPlans()
  const seen = (change, dialect = 'eess-md') => {
    const descriptions = described()
    change(descriptions.apis.get(dialect))
    return new Set(
      plans.flatMap(({ chain, inside }) =>
        unwritten(descriptions, chain, inside)
          .map(({ step, why }) => `${step}: ${why}`)
          .filter((what) => !NOT_AS_DESCRIBED.has(what)),
      ),
    )
  }
  const docs = (md) => md.classes.find((c) => c.name === 'DocsRuleBuilder')
  assert.deepEqual(
    [...seen((md) => (docs(md).methods.find((m) => m.name === 'haveSection').role = 'query'))],
    ['DocsRuleBuilder.haveSection(): a query, where a step stands'],
  )
  assert.deepEqual(
    [...seen((md) => (md.functions.find((f) => f.name === 'corpus').role = 'query'))],
    ['corpus(): a query, given as a value'],
  )
  assert.deepEqual(
    [...seen((md) => (md.functions.find((f) => f.name === 'docs').role = 'value'))],
    ['docs(): a value, which starts no rule'],
  )
  // A rest parameter's type is one argument's; its TypeScript type is their list, which no argument is.
  const restIsAList = ({ classes }) => {
    const { params } = classes.flatMap((c) => c.methods).find((m) => m.name === 'excluding')
    const { ts, ...one } = params[0].type
    params[0].type = { ts, list: one }
  }
  assert.deepEqual(
    [...new Set([...seen(restIsAList, 'kernel')].map((what) => what.split('.')[1]))],
    ['excluding(): patterns: no list'],
  )
})

/** The recorded heads whose `from` is not the description's, and why: a new one is a name the recorder no longer writes. */
const FROM_ELSEWHERE = [
  [
    "the module's own name, as those cases' own recorder wrote it",
    [
      'adrCitationStats from crossvalidate:md-ts',
      'adrCitationsResolve from crossvalidate:md-ts',
      'and from core:combinators',
      'citedScenarioSites from crossvalidate:gherkin-ts',
      'classes from mermaid:builders/class-rule-builder',
      'codeBlocks from md:builders/code-blocks',
      'corpus from md:corpus',
      'corpusFromText from md:corpus',
      'correspondence from core:correspondence',
      'diagram from mermaid:core/diagram',
      'diagramMatchesCode from crossvalidate:mermaid-ts',
      'embeddedDiagramStats from crossvalidate:md-mermaid',
      'embeddedDiagramsMatchCode from crossvalidate:md-mermaid',
      'features from gherkin:load',
      'files from crossvalidate:files',
      'not from core:combinators',
      'or from core:combinators',
      'project from ts:core/project',
      'scenarioExemptionsCurrent from crossvalidate:gherkin-ts',
      'scenarioTestStats from crossvalidate:gherkin-ts',
      'scenarioTestsResolve from crossvalidate:gherkin-ts',
      'scenarios from gherkin:builder',
      'scenariosCovered from crossvalidate:gherkin-ts',
    ],
  ],
  [
    'the cases of the host calls (`cases/host/eess-md.json`), which name none',
    [
      'docs from nowhere',
      'fields from nowhere',
      'pointers from nowhere',
      'predicateHaveField from nowhere',
      'vocabulary from nowhere',
    ],
  ],
  [
    "the kernel's function, from the package that exports it again (`reExports`)",
    [
      'defineCondition from @nielspeter/eess-ts',
      'definePredicate from @nielspeter/eess-ts',
      'silent from @nielspeter/eess-ts',
    ],
  ],
  [
    'the file `rules/metrics` exports them from, as the recorder of the element cases named it',
    [
      'maxFunctionComplexity from @nielspeter/eess-ts/rules/metrics-function',
      'maxFunctionLines from @nielspeter/eess-ts/rules/metrics-function',
      'maxFunctionParameters from @nielspeter/eess-ts/rules/metrics-function',
    ],
  ],
].flatMap(([, pairs]) => pairs)

test("a recorded plan's head is of the entry point its description says", () => {
  const descriptions = described()
  const heads = new Map(
    recordedPlans().map(({ chain: [head], file }) => [
      `${head.name} from ${head.from ?? 'nowhere'}`,
      { head, file },
    ]),
  )
  const differs = [...heads]
    .filter(([, { head }]) =>
      descriptions.functionsNamed(head.name).every(({ function: f }) => f.plan?.from !== head.from),
    )
    .map(([pair]) => pair)
  assert.ok(heads.size > 250, `${heads.size} pairs of a name and an entry point read`)
  assert.deepEqual(differs.sort(), [...FROM_ELSEWHERE].sort())
})
