/**
 * A builder class written outside eess-ts on eess-ts's own `RuleBuilder` or `TerminalBuilder`
 * (`class Mine extends RuleBuilder<T> { getElements() { … } }`): no plan of eess-ts names its
 * elements, which are its own `getElements()`. Judged natively over those elements, every function
 * the caller wrote called back across the seam (ADR-025 clause 6), as the kernel judges a builder
 * written outside eess on its own `RuleBuilder` (finding 4630); or refused by name.
 *
 * The engine (`eess-ts-native`'s `outside.rs`) runs eess-ts's pipeline around the builder:
 * `collectWithAssertionGuard`, `RuleBuilder.collectViolations()` (the predicate partition and its
 * undecided door, the empty selection's finding), the vacuity findings, then the filters and the
 * terminal. Here are only the builder's declaration, read as data, and the calls back: its
 * `getElements()`, its predicates' `test`/`undecided`, its conditions' `evaluate`, and each method
 * of eess-ts's builder its class overrides, called when eess-ts would call it.
 */
import type { CollectResult } from '@nielspeter/eess'
import { ArchConfigError, assertsCardinality } from '@nielspeter/eess'
import {
  nativeDecline,
  nativeJudged,
  nativeReceiptOf,
  nativeUnrecorded,
  nativeViolationOf,
  isRecord,
} from '@nielspeter/eess/internal'
import {
  conditionContextFrom,
  declaredGlobsOf,
  ruleDescriptionFrom,
} from '@nielspeter/eess/internal'
import {
  baseClasses,
  replay,
  terminalFields,
  nativeAskTs,
  registerNativeStranger,
  judged,
  type Terminal,
} from './native-collect.js'
import { nativeIsAsked as isAsked, NativeHostError } from '@nielspeter/eess/internal'
import type { Node } from 'ts-morph'
import { isNode } from './node-kinds.js'
import { thrownOf } from './native-call.js'
import { getElementName, getElementFile, getElementLine } from './core/violation.js'
import { rec, list, nums, str, member, callMethod, classNameOf, protoOf } from './native-read.js'

const DIALECT = 'eess-ts'

/** The methods of eess-ts's builders a class written outside it may override, each called back. */
const HOOKS = [
  'assertsSomething',
  'assertionAdvice',
  'describeRule',
  'getProject',
  'globs',
  'assertsCardinality',
  'narrowingHint',
  'examinedUnitNoun',
  'emptyDeclarationAdvice',
  'declaresEmpty',
  'ownsDiscoveryDiagnosis',
  'zeroSubjectsAdvice',
  'zeroSubjectsViolation',
  'buildConditionContext',
  'collectViolations',
  'filterElements',
  'examinedUnits',
] as const

/** The eess-ts base the builder's class extends (the nearest), and whether it is `RuleBuilder`. */
function baseOf(builder: object): { proto: object; rule: boolean } | undefined {
  let proto = protoOf(builder)
  while (proto !== null && proto !== Object.prototype) {
    if (baseClasses.has(member(proto, 'constructor'))) {
      // `RuleBuilder` writes `collectViolations()`; `TerminalBuilder` declares it abstract.
      return { proto, rule: Object.prototype.hasOwnProperty.call(proto, 'collectViolations') }
    }
    proto = protoOf(proto)
  }
  return undefined
}

/** `getProject()` as the engine reads it: its tsconfig's path and how many files it loaded. */
function projectFacts(p: unknown): Record<string, unknown> | null {
  if (p === undefined || p === null) return null
  const files = callMethod(p, 'getSourceFiles')
  return {
    tsConfigPath: str(member(p, 'tsConfigPath')) ?? null,
    loaded: typeof member(p, 'getSourceFiles') === 'function' ? list(files).length : null,
  }
}

/**
 * The engine's receipt (or the terminal's outcome, as `native-collect.ts` replays one) for such a
 * builder; `undefined` where it is not judged, which the caller refuses by `why`.
 */
function nativeStrangerCollected(
  builder: object,
  subject: string,
  why: string,
  terminal: Terminal | undefined,
): CollectResult | undefined {
  void why
  const asked = ask(
    builder,
    subject,
    terminal === undefined ? {} : terminalFields(subject, terminal),
  )
  if (asked === undefined) return undefined
  const { line } = asked
  if (line['judged'] !== true)
    return nativeDecline(DIALECT, subject, 'rule-kind-not-ported', String(line['reason']))
  nativeJudged(DIALECT)
  return terminal === undefined
    ? nativeReceiptOf(rec(line['receipt']))
    : replay(subject, terminal, line, [])
}

/** What the denominator counts a native `subjects()` and `select()` under, as `native-collect.ts` does. */
const TALLY = { subjects: 'eess-ts subjects()', select: 'eess-ts select()' } as const

/**
 * `subjects()` (`this.filterElements()`), `select({ label, identify })` or eess-ts's own
 * `filterElements()` of such a builder on eess-ts's `RuleBuilder`: the elements of its own
 * `getElements()` every predicate admits, the engine's partition and door; `undefined` for a
 * builder that is not one. `subjects()` of a class that overrides `filterElements()` is what its
 * own answers, called here (finding 6001); its override reaches eess-ts's own through `super`.
 */
function nativeStrangerSelected(
  builder: object,
  door: 'subjects' | 'select' | 'filterElements',
): { elements: unknown[]; sourceEmpty: boolean } | undefined {
  const at = baseOf(builder)
  if (at === undefined || !at.rule) return undefined
  if (
    door === 'subjects' &&
    member(builder, 'filterElements') !== member(at.proto, 'filterElements')
  ) {
    const own = callMethod(builder, 'filterElements')
    if (!Array.isArray(own))
      return nativeDecline(
        TALLY.subjects,
        'subjects()',
        'rule-kind-not-ported',
        `filterElements() of a ${classNameOf(builder, 'builder')}, a builder class written outside eess-ts, answered no array: eess-ts hands back what it answers, which this host does for an array only`,
      )
    return { elements: list(own), sourceEmpty: false }
  }
  const read = door === 'select' ? 'select' : 'subjects'
  const subject = `${door}()`
  const asked = ask(builder, subject, { [read]: true })
  if (asked === undefined) return undefined
  const { line, elements } = asked
  if (line['judged'] !== true)
    return nativeDecline(TALLY[read], subject, 'rule-kind-not-ported', String(line['reason']))
  nativeJudged(TALLY[read])
  return {
    elements: nums(line['elements']).map((i) => elements()[i]),
    sourceEmpty: line['sourceEmpty'] === true,
  }
}

/**
 * A crossProject side over such a builder (`side(name, builder, keyFn)`), as the plan holds it: each
 * of its `subjects()` (the engine's, as above) with the keys the adopter's `keyFn` gives it
 * (`toKeyArray`), and where a finding about it stands as `keyViolations` reads it (its node's
 * name, file and line; `null` for a subject that is no node, which a finding names by its key).
 * `undefined` for a builder that is not one on eess-ts's `RuleBuilder`.
 */
function nativeStrangerSide(
  builder: object,
  keyFn: (subject: unknown) => unknown,
): Record<string, unknown> | undefined {
  const selected = nativeStrangerSelected(builder, 'subjects')
  if (selected === undefined) return undefined
  const subjects = selected.elements.map((subject) => {
    const key = keyFn(subject)
    const node = nodeOf(subject)
    return {
      keys: typeof key === 'string' ? [key] : list(key),
      place:
        node === undefined
          ? null
          : {
              element: getElementName(node),
              file: getElementFile(node),
              line: getElementLine(node),
            },
    }
  })
  return { outside: { subjects } }
}

/** A builder's `_silentIndices` or `_unstatedIndices` (a `Set` of numbers), as a list. */
function indicesOf(v: unknown): number[] {
  return v instanceof Set ? [...v].filter((i): i is number => typeof i === 'number') : []
}

/** `toNode` (`correspondence-findings.ts`): the subject as a node, or the node it bears. */
function nodeOf(subject: unknown): Node | undefined {
  if (isNode(subject)) return subject
  if (
    typeof subject === 'object' &&
    subject !== null &&
    'getNode' in subject &&
    typeof subject.getNode === 'function'
  ) {
    const node = callMethod(subject, 'getNode')
    if (isNode(node)) return node
  }
  return undefined
}

/**
 * A predicate's or condition's description as eess-ts writes it into a sentence (`[d].join('')`,
 * core's `ruleDescriptionOf`), and its type where it is no text: `buildImperative` reads a lone
 * condition's own (`cond.replace(…)`), which the engine throws for as JavaScript does.
 */
function described(d: unknown): { description: string; type?: string } {
  return {
    description: [d].join(''),
    ...(typeof d === 'string' ? {} : { type: d === null ? 'null' : typeof d }),
  }
}

/** A condition as the engine reads it: its description and whether it asserts cardinality. */
function conditionOf(c: unknown): Record<string, unknown> {
  return {
    ...described(member(c, 'description')),
    cardinality: typeof c === 'object' && c !== null && assertsCardinality(c),
  }
}

/** The descriptions of the predicates placed after `.should()`, as the advice's template literal writes each. */
function misplacedOf(v: unknown): string[] {
  return list(v).map((d) => String(d))
}

/**
 * One request about such a builder, its functions answered here: the line, past the caller's own
 * throw and eess-ts's `ArchConfigError`, and the elements its `getElements()` gave.
 */
function ask(
  builder: object,
  subject: string,
  fields: Record<string, unknown>,
): { line: Record<string, unknown>; elements: () => unknown[] } | undefined {
  const at = baseOf(builder)
  if (at === undefined) return undefined
  const b = (name: string): unknown => member(builder, name)
  const call = (name: string, ...args: unknown[]): unknown => callMethod(builder, name, ...args)
  const hooks = HOOKS.filter((name) => b(name) !== member(at.proto, name))
  const meta = b('_metadata')
  const predicates = at.rule ? list(b('_predicates')) : []
  const conditions = at.rule ? list(b('_conditions')) : []
  const plan = {
    base: at.rule ? 'RuleBuilder' : 'TerminalBuilder',
    class: classNameOf(builder, 'builder'),
    hooks,
    id: str(member(meta, 'id')),
    suggestion: str(member(meta, 'suggestion')),
    docs: str(member(meta, 'docs')),
    declarationSpelling: str(member(meta, 'declarationSpelling')),
    reason: b('_reason'),
    expectEmpty: b('_expectEmpty') === true,
    requireNonEmpty: b('_requireNonEmpty') === true,
    severity: b('_severity'),
    accepted: b('_acceptedWarnings'),
    exclusions: list(b('_exclusions')).map((x) =>
      x instanceof RegExp ? { regex: x.source, flags: x.flags } : x,
    ),
    silent: indicesOf(b('_silentIndices')),
    unstated: indicesOf(b('_unstatedIndices')),
    expectAllExcluded: b('_expectAllExcluded') === true,
    ...(at.rule
      ? {
          project: projectFacts(b('project')),
          // Whether a selection holding it is three-valued: `partition` reads `p.undecided` (finding 5712).
          predicates: predicates.map((p) => ({
            ...described(member(p, 'description')),
            ...(member(p, 'undecided') ? { undecided: true } : {}),
          })),
          conditions: conditions.map(conditionOf),
          misplaced: misplacedOf(b('_misplaced')),
          reachedShould: b('_reachedShould') === true,
          globs:
            predicates.some((p) => member(p, 'globs') !== undefined) ||
            conditions.some((c) => member(c, 'globs') !== undefined),
        }
      : {}),
  }
  let elements: unknown[] = []
  // What the class's own `filterElements()` answered last: each condition is handed it.
  let filtered: unknown[] = []
  let ownContext: unknown
  let context: unknown
  const atIndex = (c: Record<string, unknown>): unknown[] =>
    nums(c['elements']).map((i) => elements[i])
  const answer = (c: Record<string, unknown>): Record<string, unknown> => {
    switch (c['call']) {
      case 'elements':
        // The caller's own `getElements()`, called back: not eess's JavaScript engine answering
        // `getElements()`, which the seam would count as such at the top level.
        elements = list(nativeUnrecorded(() => call('getElements')))
        return { count: elements.length }
      case 'filtered': {
        // The class's own `filterElements()`, called back where `evaluate()` and `examinedUnits()`
        // call it (finding 6001); a value that is no array the engine refuses by name.
        const own = call('filterElements')
        if (!Array.isArray(own)) return { count: null, type: own === null ? 'null' : typeof own }
        filtered = list(own)
        return { count: filtered.length }
      }
      case 'judge': {
        const p = predicates[Number(c['fn'])]
        if (p === undefined)
          return { threw: 'the engine named a predicate this rule does not hold' }
        // As the context that reads it asks it (`judged`, findings 5712, 5713, 5714).
        if (!isAsked(p)) return { threw: 'the engine named a predicate that is not an object' }
        const reader = judged(p, c['read'])
        return { values: atIndex(c).map((e) => reader(e)) }
      }
      case 'evaluate': {
        const condition = conditions[Number(c['fn'])]
        if (condition === undefined)
          return { threw: 'the engine named a condition this rule does not hold' }
        // One context per collection, as `evaluate()` makes it once for every condition.
        if (c['own'] === true) context = ownContext
        else if (context === undefined) {
          const k = rec(c['context'])
          context = {
            rule: k['rule'],
            because: k['because'] ?? undefined,
            ruleId: k['ruleId'] ?? undefined,
            suggestion: k['suggestion'] ?? undefined,
            docs: k['docs'] ?? undefined,
          }
        }
        // The list the class's `filterElements()` answered, itself, as `evaluate()` hands it.
        const handed = c['filtered'] === true ? filtered : atIndex(c)
        const found = list(callMethod(condition, 'evaluate', handed, context))
        return { violations: found, keys: found.map((v) => (isRecord(v) ? Object.keys(v) : [])) }
      }
      case 'collect': {
        const r = call('collectViolations')
        const found = list(r)
        const examined = member(r, 'examined')
        return {
          violations: [...found],
          keys: found.map((v) => (isRecord(v) ? Object.keys(v) : [])),
          evidence:
            typeof examined === 'number'
              ? {
                  examined,
                  sourceEmpty: member(r, 'sourceEmpty'),
                  declaredEmpty: member(r, 'declaredEmpty'),
                }
              : null,
        }
      }
      case 'hook':
        return hookAnswer(c)
    }
    return { threw: `the engine asked a ${String(c['call'])} this builder does not answer` }
  }
  const hookAnswer = (c: Record<string, unknown>): Record<string, unknown> => {
    const name = String(c['name'])
    switch (name) {
      case 'describeRule': {
        const d = call(name)
        return { value: { rule: member(d, 'rule'), id: member(d, 'id') } }
      }
      case 'getProject':
        return { value: projectFacts(call(name)) }
      case 'globs':
        return { value: list(call(name)).length }
      case 'zeroSubjectsViolation': {
        const v = call(name, c['project'] === 'own' ? b('project') : call('getProject'))
        return { value: v, keys: isRecord(v) ? Object.keys(v) : [] }
      }
      case 'buildConditionContext':
        ownContext = call(name)
        return { value: ownContext ?? null }
    }
    if (!HOOKS.some((hook) => hook === name)) return { threw: `not a hook: ${name}` }
    return { value: call(name) ?? null }
  }
  const request = { op: 'rule', id: subject, plan: { outside: plan }, collect: true, ...fields }
  // The caller's own function threw: its error, as eess-ts's own call would have thrown it (`nativeAskTs`).
  const line = nativeAskTs(subject, request, answer)
  if (typeof line['threw'] === 'string') throw new NativeHostError(line['threw'])
  const config = rec(line['configError'])
  if (typeof config['subject'] === 'string' && typeof config['message'] === 'string')
    throw new ArchConfigError(config['subject'], config['message'])
  // What JavaScript throws reading a first cause that is `null` (finding 5711).
  const read = line['thrown']
  if (isRecord(read)) throw thrownOf(read)
  return { line, elements: () => elements }
}

/**
 * eess-ts's own `zeroSubjectsAdvice()` or `zeroSubjectsViolation(project)` of such a builder, as
 * its override calls it through `super` (or as it is asked of a class that does not override it):
 * the engine's, every other method it reads the class's own, called back (finding 5324);
 * `undefined` for a builder that is not one.
 */
function nativeStrangerBase(
  builder: object,
  method: 'zeroSubjectsAdvice' | 'zeroSubjectsViolation' | 'collectViolations',
  project?: unknown,
): unknown {
  const subject = `${method}()`
  const asked = ask(builder, subject, {
    base: method,
    ...(method === 'zeroSubjectsViolation' ? { project: projectFacts(project) } : {}),
  })
  if (asked === undefined) return undefined
  const { line } = asked
  if (line['judged'] !== true)
    return nativeDecline(DIALECT, subject, 'rule-kind-not-ported', String(line['reason']))
  nativeJudged(DIALECT)
  // `RuleBuilder.collectViolations()`: the engine's receipt, each finding as the host's object.
  if (method === 'collectViolations') return nativeReceiptOf(rec(line['value']))
  return method === 'zeroSubjectsViolation' ? nativeViolationOf(rec(line['value'])) : line['value']
}

/**
 * What eess-ts's own `RuleBuilder` (`rule: true`) or `TerminalBuilder` says of a rule as declared,
 * asked of such a builder (or of one that changes an eess-ts builder, or of an object that is no
 * builder) as the class does not override it or calls it through `super`: `describeRule()`,
 * `globs()`, `assertsSomething()`, `assertionAdvice()`, `assertsCardinality()`, `declaresEmpty()`,
 * and `buildConditionContext()` of a `RuleBuilder`. Each is the engine's (`outside.rs`, finding
 * 5956's step 8) over the declaration as the builder holds it; the caller's own metadata and reason
 * are joined to the engine's sentence as eess-ts joins them (core's `ruleDescriptionFrom`,
 * `conditionContextFrom`), and a `RuleBuilder`'s globs are its predicates' and conditions' own
 * trees (core's `declaredGlobsOf`). None reads the project or a method of the class.
 */
function nativeStrangerFact(builder: object, method: string, rule: boolean): unknown {
  const b = (name: string): unknown => member(builder, name)
  if (method === 'globs' && rule) {
    const trees: unknown = Reflect.apply(declaredGlobsOf, undefined, [
      b('_predicates'),
      b('_conditions'),
    ])
    return trees
  }
  const subject = `${method}()`
  const meta = b('_metadata')
  const plan = {
    base: rule ? 'RuleBuilder' : 'TerminalBuilder',
    class: classNameOf(builder, 'builder'),
    hooks: [],
    id: member(meta, 'id'),
    reason: b('_reason'),
    expectEmpty: b('_expectEmpty'),
    ...(rule
      ? {
          predicates: list(b('_predicates')).map((p) => described(member(p, 'description'))),
          conditions: list(b('_conditions')).map(conditionOf),
          misplaced: misplacedOf(b('_misplaced')),
          reachedShould: b('_reachedShould') === true,
        }
      : {}),
  }
  const line = nativeAskTs(subject, {
    op: 'rule',
    id: subject,
    plan: { outside: plan },
    base: method,
  })
  // What JavaScript throws reading a lone condition's description that is no text.
  const read = line['thrown']
  if (isRecord(read)) throw thrownOf(read)
  if (line['judged'] !== true)
    return nativeDecline(DIALECT, subject, 'rule-kind-not-ported', String(line['reason']))
  nativeJudged(DIALECT)
  const value = line['value']
  const said = rec(value)
  switch (method) {
    case 'describeRule': {
      const description: unknown = Reflect.apply(ruleDescriptionFrom, undefined, [
        {
          metadata: meta,
          reason: b('_reason'),
          rule: said['rule'],
          imperativeFallback: said['imperative'] ?? undefined,
        },
      ])
      return description
    }
    case 'buildConditionContext': {
      const context: unknown = Reflect.apply(conditionContextFrom, undefined, [
        { metadata: meta, reason: b('_reason'), rule: said['rule'] },
      ])
      return context
    }
    case 'declaresEmpty':
      return value ?? undefined
  }
  return value
}

// Registered rather than imported by `native-collect.ts`, which this module imports (no cycle).
registerNativeStranger({
  collected: nativeStrangerCollected,
  selected: nativeStrangerSelected,
  side: nativeStrangerSide,
  base: nativeStrangerBase,
  fact: nativeStrangerFact,
})
