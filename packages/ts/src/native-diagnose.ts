/**
 * eess-ts's `diagnose(rules, project?)`, answered by the native engine (finding 4675): what each
 * rule says of itself is its own method's answer, asked of this host when the engine asks it, in
 * the order `diagnose.ts` asks it; what the project says (it loaded nothing, which globs can never
 * match, and why) is the engine's (`eval::diagnose::diagnose_asked`). The JavaScript of
 * `diagnose.ts` answers only in the survey (`EESS_NATIVE_SURVEY`), counted as JavaScript work.
 */
import { nativeDecline, nativeJudged } from '@nielspeter/eess/internal'
import type { GlobPosition } from '@nielspeter/eess'
import type { GlobFault } from './core/glob-diagnosis.js'
import type { OnDisk } from './core/disk-set.js'
import { TerminalBuilder } from './core/terminal-builder.js'
import { nativeForbiddenTargets, nativeProjectPlan, nativeAskTs } from './native-collect.js'
import { recs, str, num, member, callMethod } from './native-read.js'

/** What the denominator counts a native `diagnose()` under. */
const TALLY = 'eess-ts diagnose()'
const SUBJECT = 'diagnose()'

/** A `DiagnosticFinding` (`diagnose.ts`), as the engine writes it. */
interface Finding {
  readonly kind: Kind
  readonly rule: string
  readonly origin?: string
  readonly glob?: string
  readonly position?: GlobPosition
  readonly fault?: GlobFault
  readonly onDisk?: OnDisk
  readonly advice: string
}

type Kind =
  | 'dead-glob'
  | 'no-condition'
  | 'project-unknown'
  | 'project-empty'
  | 'zero-subjects'
  | 'inert'
  | 'deferred-warning'
const KINDS: readonly Kind[] = [
  'dead-glob',
  'no-condition',
  'project-unknown',
  'project-empty',
  'zero-subjects',
  'inert',
  'deferred-warning',
]
const POSITIONS: readonly GlobPosition[] = ['selector', 'discovery', 'condition', 'exclusion']
const FAULTS: readonly GlobFault[] = ['dot-segment', 'unanchored', 'file-not-folder', 'no-match']
const ON_DISK: readonly OnDisk[] = ['holds-typescript', 'no-typescript', 'absent', 'not-determined']

/** The finding the engine wrote, its keys in its order; `undefined` for one the schema does not allow. */
function findingOf(v: Record<string, unknown>): Finding | undefined {
  const kind = KINDS.find((k) => k === v['kind'])
  const rule = str(v['rule'])
  const advice = str(v['advice'])
  if (kind === undefined || rule === undefined || advice === undefined) return undefined
  const origin = str(v['origin'])
  const glob = str(v['glob'])
  const position = POSITIONS.find((p) => p === v['position'])
  const fault = FAULTS.find((f) => f === v['fault'])
  const onDisk = ON_DISK.find((d) => d === v['onDisk'])
  return {
    kind,
    rule,
    ...(origin === undefined ? {} : { origin }),
    ...(glob === undefined ? {} : { glob }),
    ...(position === undefined ? {} : { position }),
    ...(fault === undefined ? {} : { fault }),
    ...(onDisk === undefined ? {} : { onDisk }),
    advice,
  }
}

/** A method's answer as `diagnose.ts` reads it: `null` where the rule has no such method. */
function answerOf(rule: object, method: string): unknown {
  switch (method) {
    case 'describeRule': {
      const described = callMethod(rule, 'describeRule')
      if (described === undefined || described === null) return null
      const id = member(described, 'id')
      const text = member(described, 'rule')
      return {
        ...(typeof id === 'string' ? { id } : {}),
        ...(typeof text === 'string' ? { rule: text } : {}),
      }
    }
    case 'assertionAdvice': {
      // `rule.assertionAdvice?.() ?? TerminalBuilder.prototype.assertionAdvice.call(rule)`
      const own = callMethod(rule, 'assertionAdvice')
      const base: unknown = Reflect.get(TerminalBuilder.prototype, 'assertionAdvice')
      const advice: unknown =
        own ?? (typeof base === 'function' ? Reflect.apply(base, rule, []) : undefined)
      return typeof advice === 'string' ? advice : String(advice)
    }
    case 'globs': {
      const trees = callMethod(rule, 'globs')
      return trees ?? []
    }
    case 'assertsSomething':
    case 'declaresEmpty':
    case 'assertsCardinality': {
      const answer = callMethod(rule, method)
      return typeof answer === 'boolean' ? answer : null
    }
    case 'examinedUnits': {
      const answer = callMethod(rule, method)
      return typeof answer === 'number' ? answer : null
    }
    case 'forbiddenTargets':
      return nativeForbiddenTargets(rule)
    case 'zeroSubjectsAdvice':
    case 'inertAdvice':
    case 'deferredWarningAdvice': {
      const answer = callMethod(rule, method)
      const written: unknown = answer
      return answer === undefined || answer === null
        ? null
        : typeof answer === 'string'
          ? answer
          : String(written)
    }
    default:
      return null
  }
}

/** An `OrphanExclusion` (`orphan-exclusions.ts`), as the engine writes it. */
interface Orphan {
  readonly ruleId: string
  readonly file: string
  readonly line: number
  readonly advice: string
}

/** A project's plan and `tsConfigPath`, or a decline where it has no plan. */
function projectOf(target: object): { plan: unknown; tsConfigPath: string } {
  const plan = nativeProjectPlan(target)
  const tsConfigPath = str(member(target, 'tsConfigPath'))
  if (plan === undefined || tsConfigPath === undefined) {
    return nativeDecline(
      TALLY,
      SUBJECT,
      'value-not-data',
      'a project a rule is read against that has no plan',
    )
  }
  return { plan, tsConfigPath }
}

/**
 * `orphanExclusions(rules, options)` by the engine (finding 4675): the rules' ids and projects are
 * read here, as `orphan-exclusions.ts` reads them; the projects' comments are the engine's.
 * `onFileScanned` is called for each file the engine read, as eess-ts calls it. `undefined` only in
 * the survey, where `orphan-exclusions.ts` answers and is counted.
 */
export function nativeOrphanExclusions(
  rules: readonly object[],
  options:
    | {
        readonly ruleFilesChecked?: number
        readonly ruleFilesTotal?: number
        readonly onFileScanned?: (parsed: boolean) => void
      }
    | undefined,
): Orphan[] {
  const ids: (string | null)[] = []
  const named: object[] = []
  for (const rule of rules) {
    const id = member(callMethod(rule, 'describeRule'), 'id')
    ids.push(typeof id === 'string' ? id : null)
    const project = callMethod(rule, 'getProject')
    if (
      project !== undefined &&
      project !== null &&
      typeof project === 'object' &&
      !named.includes(project)
    )
      named.push(project)
  }
  const orphans = {
    ids,
    projects: named.map(projectOf),
    ...(options?.ruleFilesChecked === undefined ? {} : { checked: options.ruleFilesChecked }),
    ...(options?.ruleFilesTotal === undefined ? {} : { total: options.ruleFilesTotal }),
  }
  const line = nativeAskTs('orphanExclusions()', { op: 'diagnose', orphans })
  if (line['diagnosed'] !== true)
    return nativeDecline(
      TALLY,
      'orphanExclusions()',
      'rule-kind-not-ported',
      String(line['reason']),
    )
  const found = recs(line['orphans']).map((o) => {
    const ruleId = str(o['ruleId'])
    const file = str(o['file'])
    const at = num(o['line'])
    const advice = str(o['advice'])
    return ruleId === undefined || file === undefined || at === undefined || advice === undefined
      ? undefined
      : { ruleId, file, line: at, advice }
  })
  const kept = found.filter((o): o is Orphan => o !== undefined)
  if (kept.length !== found.length)
    return nativeDecline(
      TALLY,
      'orphanExclusions()',
      'rule-kind-not-ported',
      'an orphan the schema does not allow',
    )
  const scanned = line['scanned']
  if (Array.isArray(scanned))
    for (const parsed of scanned) options?.onFileScanned?.(parsed === true)
  nativeJudged(TALLY)
  return kept
}

/** What `diagnose()` says, and for `doctor` what meets each glob that the rules forbid an import by, as the engine writes it. */
interface Diagnosis {
  readonly findings: Finding[]
  readonly targets: Record<string, unknown>[]
}

/**
 * `diagnose(rules, project)` by the engine; `undefined` only in the survey, where `diagnose.ts`
 * answers and is counted. A rule's method that throws throws here, as it would there.
 */
export function nativeDiagnose(rules: readonly object[], project: object | undefined): Finding[] {
  return nativeDiagnosis(rules, project).findings
}

/** {@link nativeDiagnose}, whole. */
export function nativeDiagnosis(rules: readonly object[], project?: object): Diagnosis {
  // `rule.getProject?.() ?? project`: each project object once, by its number.
  const numbered = new Map<object, number>()
  const projects: { plan: unknown; tsConfigPath: string }[] = []
  const targets: (number | null)[] = rules.map((rule) => {
    const own = callMethod(rule, 'getProject')
    const target: unknown = own ?? project
    if (target === undefined || target === null || typeof target !== 'object') return null
    const known = numbered.get(target)
    if (known !== undefined) return known
    numbered.set(target, projects.length)
    projects.push(projectOf(target))
    return projects.length - 1
  })
  // What a rule's method throws is thrown again, its own error (`nativeAskTs`).
  const host = (call: Record<string, unknown>): Record<string, unknown> => {
    const at = num(call['rule'])
    const rule = at === undefined ? undefined : rules[at]
    const method = str(call['method'])
    if (rule === undefined || method === undefined)
      return { threw: 'the engine asked of a rule diagnose() was not handed' }
    return { value: answerOf(rule, method) }
  }
  const line = nativeAskTs(
    SUBJECT,
    { op: 'diagnose', diagnose: { rules: rules.length, projects, targets } },
    host,
  )
  if (line['diagnosed'] !== true) {
    return nativeDecline(
      TALLY,
      SUBJECT,
      'rule-kind-not-ported',
      String(line['reason'] ?? line['threw']),
    )
  }
  const findings = recs(line['findings']).map(findingOf)
  const kept = findings.filter((f): f is Finding => f !== undefined)
  if (kept.length !== findings.length)
    return nativeDecline(
      TALLY,
      SUBJECT,
      'rule-kind-not-ported',
      'a finding the schema does not allow',
    )
  nativeJudged(TALLY)
  return { findings: kept, targets: recs(line['targets']) }
}

/**
 * A project's file paths as the engine reads them (`pathUniverse(project)`'s `filePaths`, finding
 * 4749): what `agentGuardrails`' `ruleFiles` check and the vacuity advice derive their globs'
 * universe from, so no ts-morph project is made for it. `undefined` in the survey, where
 * `path-universe.ts` reads the project and is counted, and for a project with no plan, whose files
 * are the caller's own objects.
 */
export function nativeUniversePaths(project: object): string[] {
  const plan = nativeProjectPlan(project)
  if (plan === undefined)
    return nativeDecline(TALLY, 'pathUniverse()', 'value-not-data', 'a project with no plan')
  const line = nativeAskTs('pathUniverse()', { op: 'diagnose', paths: plan })
  const paths = line['paths']
  if (
    line['diagnosed'] !== true ||
    !Array.isArray(paths) ||
    !paths.every((p) => typeof p === 'string')
  ) {
    return nativeDecline(TALLY, 'pathUniverse()', 'rule-kind-not-ported', String(line['reason']))
  }
  nativeJudged(TALLY)
  return paths
}
