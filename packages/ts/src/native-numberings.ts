/**
 * Where two ts-morphs are in play, and they number a value that crosses the view otherwise, the value
 * is refused by name (bug 0736, ADR-025 clause 6): the one eess-ts writes its numbers in (the rule's
 * project's, bug 0734), and each whose constants the rule may compare them with (`native-readers.ts`).
 *
 * What is compared is the value, not the version: the numberings themselves, bit by bit and kind by
 * kind, so a value all of them number alike crosses whatever the ts-morphs are, and a second TypeScript
 * is only read where the versions differ. A project the caller built by hand is read by the ts-morph
 * that made it; where that one cannot be found, how its own program is numbered is checked first.
 */
import { dirname } from 'node:path'
import {
  adopterFor,
  adopterTsMorphAt,
  anchorIn,
  carriedBy,
  enumOf,
  enumOptions,
  kindsAt,
  manifestOf,
  namedCheck,
  numberedAlike,
  numberingOf,
  tsMorphKinds,
  type AdopterTsMorph,
  type Producer,
  type Refuse,
  type Ts,
} from './native-typescript.js'
import { readers, ruleFileNow, tsMorphAnchorOf } from './native-readers.js'
import { callMethod, list, member } from './native-read.js'

/** The two ts-morphs of a read: the one that numbers the answer (none: the project's `typescript` does), and the reader's. */
interface Pair {
  readonly answers: AdopterTsMorph | undefined
  readonly reads: AdopterTsMorph
}

/**
 * The pairs a read of the project of `anchor` is compared for: the ts-morph that numbers its answers,
 * with each reader that carries another TypeScript version (two of one version number alike, by
 * `numberingFor`'s premise). None where every reader is that one, or there is no reader.
 */
function pairsAt(anchor: string): Pair[] {
  const answers = adopterFor(anchor)
  return readers()
    .filter((r) => r !== answers && (r.carried === undefined || r.carried !== answers?.carried))
    .map((reads) => ({ answers, reads }))
}

/** How a refusal names a ts-morph: its package and version. */
function versionOf(m: AdopterTsMorph): string {
  const { name, version } = manifestOf(m.dir)
  return `${String(name)} ${String(version)}`
}

/** {@link versionOf}, with the TypeScript it carries and its folder. */
export const tsMorphNamed = (m: AdopterTsMorph): string =>
  `${versionOf(m)} (TypeScript ${m.carried ?? m.typescript().ts.versionMajorMinor}, ${m.dir})`

/**
 * A refusal of a value the two ts-morphs of `pair` number otherwise: `what` says how, `check` what
 * compares it by name. It says what is known: that the rule file resolves the second, that an import
 * of the run's rule files brought it, or that this process has loaded it, not which of them the rule
 * compares with.
 */
function refusal(pair: Pair, anchor: string, what: string, check: string): string {
  const file = ruleFileNow()
  const answers =
    pair.answers === undefined
      ? 'the `typescript` that project resolves, which resolves no ts-morph'
      : tsMorphNamed(pair.answers)
  const its = file === undefined ? undefined : adopterTsMorphAt(file)
  const [reader, apart] =
    its === pair.reads
      ? [
          `${String(file)} resolves ${tsMorphNamed(pair.reads)}`,
          'keep the rule file in that project',
        ]
      : its !== undefined
        ? [
            `this run has loaded ${tsMorphNamed(pair.reads)}, which no rule file of it resolves, so an import brought it, and eess-ts cannot see whether the rule compares with its constants`,
            'check these rules in a run that does not import it',
          ]
        : [
            `this process has loaded ${tsMorphNamed(pair.reads)}, and eess-ts cannot see which ts-morph's constants the rule compares with`,
            'run the rules of each ts-morph in a process of its own',
          ]
  return (
    `${what}. eess-ts answers for ${anchor} in the numbering of ${answers}; ${reader}. ` +
    `Fix: install one ts-morph version for both, or compare by name with ${check}, which does not depend on numbering, or ${apart}.`
  )
}

/** What `here` and `there`, a value's names in the answer's numbering and in the reader's, say of it. */
function twoNames(
  name: string,
  here: readonly string[],
  there: readonly string[],
  pair: Pair,
): string {
  const said = (names: readonly string[]): string =>
    names.length === 0 ? `no ${name}` : `${name}.${names.join('/')}`
  return `is ${said(here)} as eess-ts numbers it and ${said(there)} as ${versionOf(pair.reads)} does`
}

// ─── Kinds ───────────────────────────────────────────────────────────────────────────────────────

type KindTable = Readonly<Record<string, number | string | undefined>>

/** Each kind's names by its number: no `First…`/`Last…` alias, which names a place in the list, not a kind. */
function kindNames(table: KindTable): Map<number, string[]> {
  const names = new Map<number, string[]>()
  for (const [name, kind] of Object.entries(table))
    if (typeof kind === 'number' && !/^(First|Last)/.test(name))
      names.set(kind, [...(names.get(kind) ?? []), name])
  return names
}

/** The kinds two tables give another name, each with how a refusal says it. */
type KindsApart = ReadonlyMap<number, string>
const apartByPair = new Map<string, KindsApart>()

/** The kinds the two ts-morphs of `pair` number otherwise, over the project of `anchor`; compared once. */
function pairApart(pair: Pair, anchor: string): KindsApart {
  const key = [dirname(anchor), pair.reads.dir, ruleFileNow()].join('\0')
  const kept = apartByPair.get(key)
  if (kept !== undefined) return kept
  const ours = kindNames(kindsAt(anchor))
  const theirs = kindNames(kindsAt(anchorIn(pair.reads)))
  const apart = new Map<number, string>()
  for (const kind of new Set([...ours.keys(), ...theirs.keys()])) {
    const a = ours.get(kind) ?? []
    const b = theirs.get(kind) ?? []
    if (a.join() === b.join()) continue
    const what = `the kind ${String(kind)} ${twoNames('SyntaxKind', a, b, pair)}`
    apart.set(kind, refusal(pair, anchor, what, namedCheck('SyntaxKind')))
  }
  apartByPair.set(key, apart)
  return apart
}

/**
 * The kinds that views of the project of `anchor` number otherwise than a reader, each with its
 * refusal; `undefined` where none can cross. Throws `TypescriptUnreadable` where a numbering cannot be
 * read.
 */
export function kindsApart(anchor: string): KindsApart | undefined {
  const apart = new Map(pairsAt(anchor).flatMap((pair) => [...pairApart(pair, anchor)]))
  return apart.size === 0 ? undefined : apart
}

// ─── Flags and options ───────────────────────────────────────────────────────────────────────────

/** The TypeScripts `pair` numbers with, for a value `p` wrote; one that cannot be read is refused. */
function numberings(pair: Pair, p: Producer, refuse: Refuse): { ours: Ts; theirs: Ts } {
  const ours = numberingOf(p, refuse) ?? p.ts
  try {
    return { ours, theirs: carriedBy(pair.reads, p.ts) }
  } catch (error) {
    return refuse(
      `the TypeScript of ${pair.reads.dir}, which the rule may compare with, cannot be read (${error instanceof Error ? error.message : String(error)}), so this value cannot be compared with its numbering.`,
    )
  }
}

/**
 * `value` of the flags enum `name`, as it crosses (answered, or passed in) in the numbering of the
 * ts-morph of `p`'s project: refused where it holds a bit the reader's ts-morph names otherwise
 * ({@link alike}). An enum the two number alike throughout is not looked into.
 */
export function flagsCross(p: Producer, name: string, value: number, refuse: Refuse): number {
  for (const pair of pairsAt(p.anchor)) {
    const { ours, theirs } = numberings(pair, p, refuse)
    if (ours === theirs || numberedAlike(ours, theirs, name)) continue
    const a = new Map(enumOf(ours, name))
    const b = new Map(enumOf(theirs, name))
    for (let i = 0; i < 32; i++) {
      const bit = 1 << i
      if ((value & bit) === 0) continue
      const here = namesOf(a, bit)
      const there = namesOf(b, bit)
      if (alike(here, there, a, b, bit)) continue
      const what = `the value holds the bit ${String(bit)}, which ${twoNames(name, here, there, pair)}`
      refuse(refusal(pair, p.anchor, what, namedCheck(name)))
    }
  }
  return value
}

/** The names `numbers` gives `value`. */
const namesOf = (numbers: ReadonlyMap<string, number>, value: number): string[] =>
  [...numbers].filter(([, v]) => v === value).map(([k]) => k)

/**
 * Whether `value`, which `a` names `here` and `b` names `there`, is one thing in both: the two share a
 * name of it, and no name of it in one is another value in the other (an alias one of them split off).
 */
function alike(
  here: readonly string[],
  there: readonly string[],
  a: ReadonlyMap<string, number>,
  b: ReadonlyMap<string, number>,
  value: number,
): boolean {
  return (
    here.some((n) => b.get(n) === value) &&
    here.every((n) => (b.get(n) ?? value) === value) &&
    there.every((n) => (a.get(n) ?? value) === value)
  )
}

/**
 * `options`, a copy in the numbering of the ts-morph of `p`'s project: each option whose value the
 * reader's ts-morph numbers otherwise is refused when it is read, and only then.
 */
export function optionsCross<T extends object>(p: Producer, options: T, refuse: Refuse): T {
  for (const pair of pairsAt(p.anchor)) {
    const { ours, theirs } = numberings(pair, p, refuse)
    if (ours === theirs) continue
    const there = enumOptions(theirs)
    for (const [option, a] of enumOptions(ours)) {
      const value: unknown = Object.getOwnPropertyDescriptor(options, option)?.value
      if (typeof value !== 'number') continue
      const b = there.get(option) ?? new Map<string, number>()
      const here = namesOf(a, value)
      if (alike(here, namesOf(b, value), a, b, value)) continue
      const what = `the option ${option} (${here.join('/') || String(value)}) is ${String(value)} as eess-ts numbers it and not as ${versionOf(pair.reads)} does`
      const why = refusal(pair, p.anchor, what, 'the name in the tsconfig')
      Object.defineProperty(options, option, { enumerable: true, get: () => refuse(why) })
    }
  }
  return options
}

// ─── A project the caller built by hand ──────────────────────────────────────────────────────────

/**
 * Why a program eess-ts did not make cannot be read as `ts` numbers it, or `undefined`: a known type's
 * flags and a file's kind, against `ts`'s own table. `by` names the TypeScript it would be read with.
 * Between the TypeScripts ts-morph 23 to 28 carry (5.5 to 6.0) these two tell apart every two that
 * number a type flag or the kind of a node a file holds otherwise (measured, bug 0736).
 */
export function programApart(program: unknown, ts: Ts, by: string): string | undefined {
  const text: unknown = callMethod(callMethod(program, 'getTypeChecker'), 'getStringType')
  const file: unknown = list(callMethod(program, 'getSourceFiles'))[0]
  return (
    madeOtherwise('TypeFlags.String', member(text, 'flags'), ts.TypeFlags.String, by) ??
    madeOtherwise('SyntaxKind.SourceFile', member(file, 'kind'), ts.SyntaxKind.SourceFile, by)
  )
}

/** Why a project that numbers `name` `theirs` cannot be read by what numbers it `ours`; `undefined` where it can, or has no such number. */
function madeOtherwise(
  name: string,
  theirs: unknown,
  ours: unknown,
  by: string,
): string | undefined {
  if (typeof theirs !== 'number' || theirs === ours) return undefined
  return (
    `the project was made by a TypeScript that numbers ${name} ${String(theirs)}, and eess-ts reads it with ${by}, which numbers it ${String(ours)}, so every number read from it would mean something else. ` +
    'Fix: make the project with that ts-morph. eess-ts does not find the one that made it among the modules this thread has loaded.'
  )
}

/** The ts-morph a project the caller built by hand is read with, as a refusal names it. */
export function readWith(project: object): string {
  const theirs = adopterFor(tsMorphAnchorOf(project))
  return theirs === undefined ? "the project's `typescript`" : tsMorphNamed(theirs)
}

/**
 * The kind numbers of `sourceFile`, a ts-morph source file of the caller's; `undefined` where it is
 * itself numbered otherwise, and a kind is then found in it by its name alone.
 */
export function callerKinds(sourceFile: unknown): KindTable | undefined {
  const kinds = tsMorphKinds(tsMorphAnchorOf(sourceFile))
  const own = member(member(sourceFile, 'compilerNode'), 'kind')
  return typeof own !== 'number' || own === kinds['SourceFile'] ? kinds : undefined
}

/** Why a matcher's kinds cannot be numbered for the nodes of `project`, which the caller built by hand; `undefined` where they can. */
export function heldKindsApart(project: object): string | undefined {
  const file: unknown = list(callMethod(project, 'getSourceFiles'))[0]
  const kind = member(member(file, 'compilerNode'), 'kind')
  const ours = tsMorphKinds(tsMorphAnchorOf(project))['SourceFile']
  return madeOtherwise('SyntaxKind.SourceFile', kind, ours, readWith(project))
}
