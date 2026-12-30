/**
 * eess-mermaid's half of the native seam (ADR-025 clause 4; the native-only prototype). A diagram
 * is loaded by eess-mermaid-native (`diagram`), every rule of a `classes()` builder is judged there
 * (`rule`: the evidenced receipt before the filters, which the kernel's terminal filters and
 * reports natively; `.select()` too), its hand-written predicates and conditions called back across
 * the seam (clause 6), the bridge is its (`bridge`), and the parser API hands back the engine's
 * data (`parse`, `read`, `function`, finding 4591): every member a user reads of langium's nodes,
 * in langium's order, without langium's own (`$container`, `$cstNode`, …). Mermaid's own parser
 * (the `mermaid` package, `mermaidParser()`) is the host's, asked through it and counted as host
 * work (finding 4592). What the engine does not judge is refused by name (clause 5).
 */
import type {
  NativeElementInfo as ElementInfo,
  NativeSelection as Selection,
} from '@nielspeter/eess/internal'
import {
  nativeAskRead,
  nativeDecline,
  nativeRecipes,
  nativeMadeHere,
  registerNativeCollector,
  isRecord,
  nativeMember as member,
  nativeRecordHead,
  nativeElementRules,
  nativeLacking,
  nativeList as list,
  nativeStrs as strings,
} from '@nielspeter/eess/internal'
import type { NativeAsker } from '@nielspeter/eess/internal'
import type { ArchProject } from './core/project.js'
import type { Diagram, ErDiagram } from './parser/ast.js'
import type { ArchClass, ArchRelationship } from './models/arch-class.js'
import type { DirectiveParseResult } from './parser/parse-directives.js'
import type { ReferenceDiagnostic } from './parser/validate-diagram.js'
import type { ErEntityInfo, ErRelationshipInfo } from './models/er-entity.js'
import { MermaidParseError } from './parser/parse-with-grammar.js'
import type { MermaidVerdict } from './mermaid-js/create-mermaid-parser.js'

const DIALECT = 'eess-mermaid'
/** eess-mermaid's engine, and the form of its answers that is read here (ADR-025 clause 3). */
const ASKER: NativeAsker = { dialect: DIALECT, answers: 1 }
const FROM = '@nielspeter/eess-mermaid'

/** A function of the package no native engine answers: refused by name (clause 5). */
function refuseJavaScript(what: string, why: string): never {
  return nativeDecline(
    DIALECT,
    what,
    'rule-kind-not-ported',
    `${what} ${why}; no native engine answers it (ADR-025 clause 5)`,
  )
}

/** What the engine's answer must hold, or a refusal that names what it lacked (clause 5). */
function lacking(subject: string, what: string): never {
  return nativeLacking(DIALECT, subject, what)
}

/** A request whose answer is `{ ok, …, errors }`: the answer, or the parse error it carries. */
function asked(subject: string, request: Record<string, unknown>): Record<string, unknown> {
  const said = nativeAskRead(ASKER, subject, request)
  if (typeof said['refused'] === 'string') return refuseJavaScript(subject, said['refused'])
  if (said['ok'] === false) throw new MermaidParseError(strings(said['errors']))
  return said
}

/**
 * The engine's data as the type eess's own function returns: a tree that holds every member a user
 * reads of langium's nodes, in langium's order (finding 4591), and what a function of the package
 * reads of a diagram's text, each as eess writes it. No type can say that of data, so this is the one
 * place the package says it without a check, written as an overload rather than an `as` (ADR-005;
 * as eess-ts's `standIns`, finding 4740); the package's own suite holds each against eess's.
 */
function engineData(what: 'class', v: object): Diagram
function engineData(what: 'er', v: object): ErDiagram
function engineData(what: 'directives', v: object): DirectiveParseResult
function engineData(what: 'references', v: object): ReferenceDiagnostic[]
function engineData(what: 'entities', v: object): ErEntityInfo[]
function engineData(what: 'erRelationships', v: object): ErRelationshipInfo[]
function engineData(_what: string, v: object): unknown {
  return v
}

/**
 * The text and grammar each tree the engine handed back was parsed from, and, once a read of it was
 * asked, what every read of its grammar answers (bug 0708: each read parsed the diagram again).
 */
const trees = new WeakMap<
  object,
  { grammar: 'class' | 'er'; text: string; reads?: Record<string, unknown> }
>()

/**
 * What the read `what` answers of `ast`, a tree the engine parsed: every read of its grammar asked
 * of the engine at its first read, in one request, and kept with the tree; `undefined` for any other
 * tree. `copy`: hand back a copy no other call shares, where the caller hands the value out as it is.
 */
function keptRead(what: string, ast: object, subject: string, copy: boolean): unknown {
  const tree = trees.get(ast)
  if (tree === undefined) return undefined
  if (tree.reads === undefined) {
    const all = read(tree.grammar === 'er' ? 'erReads' : 'classReads', tree.text, subject)
    tree.reads = isRecord(all) ? all : {}
  }
  const kept = tree.reads[what]
  return copy && kept !== undefined ? structuredClone(kept) : kept
}

/** `parseClassDiagram(text)` / `parseErDiagram(text)`: the engine's tree, as data. */
export function nativeParse(grammar: 'class', text: string): Diagram
export function nativeParse(grammar: 'er', text: string): ErDiagram
export function nativeParse(grammar: 'class' | 'er', text: string): Diagram | ErDiagram {
  const subject = grammar === 'er' ? 'parseErDiagram()' : 'parseClassDiagram()'
  const said = asked(subject, { op: 'parse', grammar, text })['ast']
  if (!isRecord(said)) return lacking(subject, 'tree')
  const ast = grammar === 'er' ? engineData('er', said) : engineData('class', said)
  trees.set(ast, { grammar, text })
  return ast
}

/** What a function of the package reads of a diagram's text (`classes`, `relationships`, …). */
function read(what: string, text: string, subject: string): unknown {
  return asked(subject, { op: 'read', what, text })['value']
}

/** The text a tree the engine handed back was parsed from, or a refusal for any other value. */
function textOf(ast: object, grammar: 'class' | 'er', subject: string): string {
  const known = trees.get(ast)
  if (known === undefined || known.grammar !== grammar) {
    return nativeDecline(
      DIALECT,
      subject,
      'value-not-data',
      `${subject} was given a tree the engine did not parse (one made by hand, or by eess's JavaScript parser)`,
    )
  }
  return known.text
}

/** `parseDirectives(ast)`, `validateReferences(ast)`, `collectEntities(ast)`, `collectErRelationships(ast)`. */
export function nativeRead(what: 'directives', ast: object, subject: string): DirectiveParseResult
export function nativeRead(what: 'references', ast: object, subject: string): ReferenceDiagnostic[]
export function nativeRead(what: 'entities', ast: object, subject: string): ErEntityInfo[]
export function nativeRead(
  what: 'erRelationships',
  ast: object,
  subject: string,
): ErRelationshipInfo[]
export function nativeRead(
  what: 'directives' | 'references' | 'entities' | 'erRelationships',
  ast: object,
  subject: string,
): DirectiveParseResult | ReferenceDiagnostic[] | ErEntityInfo[] | ErRelationshipInfo[] {
  const grammar = what === 'entities' || what === 'erRelationships' ? 'er' : 'class'
  const text = textOf(ast, grammar, subject)
  const value = keptRead(what, ast, subject, true) ?? read(what, text, subject)
  if (what === 'directives')
    return isRecord(value) ? engineData(what, value) : lacking(subject, what)
  if (!Array.isArray(value)) return lacking(subject, what)
  if (what === 'references') return engineData(what, value)
  return what === 'entities' ? engineData(what, value) : engineData(what, value)
}

/** One class as the engine reads it, each of its fields checked. */
function classData(
  v: unknown,
):
  | { name: string; stereotypes: string[]; memberNames: string[]; methodNames: string[] }
  | undefined {
  const name = member(v, 'name')
  if (typeof name !== 'string') return undefined
  return {
    name,
    stereotypes: strings(member(v, 'stereotypes')),
    memberNames: strings(member(v, 'memberNames')),
    methodNames: strings(member(v, 'methodNames')),
  }
}

/**
 * The tree of a `diagram()` project once it was read (its `ast`), so a read of the project takes the
 * tree's kept reads ({@link keptRead}) without parsing a tree no one asked for (bug 0708).
 */
const parsedTrees = new WeakMap<ArchProject, Diagram>()

/** What the read `what` answers of a project's tree, where the tree was parsed; else `undefined`. */
function keptProjectRead(what: string, project: ArchProject, subject: string): unknown {
  const tree = parsedTrees.get(project)
  return tree === undefined ? undefined : keptRead(what, tree, subject, false)
}

/** `collectClasses(project)`: each class as eess makes it, its node the project's tree's own. */
export function nativeCollectClasses(project: ArchProject): ArchClass[] {
  const subject = 'collectClasses()'
  const nodes = project.ast.classes
  return list(
    keptProjectRead('classes', project, subject) ?? read('classes', project.source, subject),
  ).map((v, i) => {
    const c = classData(v)
    const node = nodes[i]
    if (c === undefined || node === undefined)
      return lacking(subject, `class ${String(i)} of the project's tree`)
    return {
      node,
      name: c.name,
      stereotypes: c.stereotypes,
      memberNames: c.memberNames,
      methodNames: c.methodNames,
      project,
    }
  })
}

/** `collectRelationships(project)`, `label` written whatever its value, as eess writes it. */
export function nativeCollectRelationships(project: ArchProject): ArchRelationship[] {
  const subject = 'collectRelationships()'
  return list(
    keptProjectRead('relationships', project, subject) ??
      read('relationships', project.source, subject),
  ).map((r) => {
    const source = member(r, 'source')
    const target = member(r, 'target')
    const arrow = member(r, 'arrow')
    const label = member(r, 'label')
    if (typeof source !== 'string' || typeof target !== 'string' || typeof arrow !== 'string') {
      return lacking(subject, 'relationship')
    }
    return { source, target, arrow, label: typeof label === 'string' ? label : undefined }
  })
}

/**
 * `diagram(input)`, loaded by the engine; its tree is the engine's, parsed when it is read. One read
 * from a file keeps the folder it was made in (bug 0971); a diagram's own text names no folder.
 */
export function nativeDiagram(input: string): ArchProject {
  const made = nativeMadeHere((shown) => [shown(input)])
  const said = nativeAskRead(ASKER, 'diagram()', { op: 'diagram', input })
  if (said['ok'] !== true) throw new MermaidParseError(strings(said['errors']))
  const given = said['source']
  const source = typeof given === 'string' ? given : ''
  const filePath = said['filePath']
  let ast: Diagram | undefined
  const project: ArchProject = {
    source,
    ...(typeof filePath === 'string' ? { filePath } : {}),
    get ast(): Diagram {
      if (ast === undefined) {
        ast = nativeParse('class', source)
        parsedTrees.set(project, ast)
      }
      return ast
    },
  }
  nativeRecipes.set(project, [
    {
      name: 'diagram',
      from: FROM,
      args: [input],
      ...(typeof filePath === 'string' ? { made } : {}),
    },
  ])
  return project
}

/** A function over a diagram's text that answers data (`diagramKind`). */
function nativeFunction(name: string, text: string): unknown {
  const said = nativeAskRead(ASKER, `${name}()`, { op: 'function', name, text })
  if (typeof said['refused'] === 'string') return refuseJavaScript(`${name}()`, said['refused'])
  return said['value']
}

/** A function over a diagram's text that answers a string (`diagramKind`). */
export function nativeText(name: string, text: string): string {
  const value = nativeFunction(name, text)
  return typeof value === 'string' ? value : lacking(`${name}()`, 'string')
}

/** One block's reading by eess-mermaid's outcome table: its verdict, or what the parser throws for it. */
export type NativeVerdict =
  | { readonly verdict: MermaidVerdict; readonly line: number | null }
  | {
      readonly fails: { readonly message: string; readonly remedy: string }
      readonly line: number | null
    }

/** A verdict of the outcome table, each member checked (ADR-005). */
function verdictRead(v: unknown): MermaidVerdict | undefined {
  const outcome = member(v, 'outcome')
  if (outcome === 'valid') return { outcome }
  const message = member(v, 'message')
  const remedy = member(v, 'remedy')
  if (typeof message !== 'string' || typeof remedy !== 'string') return undefined
  if (outcome === 'unrecognised') return { outcome, message, remedy }
  const line = member(v, 'line')
  if (outcome === 'invalid' && (typeof line === 'number' || line === null))
    return { outcome, message, line, remedy }
  return undefined
}

/** One block's answer of `mermaidVerdicts`, each member checked. */
function nativeVerdictOf(v: unknown): NativeVerdict {
  const line = member(v, 'line')
  if (typeof line !== 'number' && line !== null) return lacking('mermaidVerdicts()', 'line')
  const fails = member(v, 'fails')
  if (fails !== undefined) {
    const message = member(fails, 'message')
    const remedy = member(fails, 'remedy')
    if (typeof message !== 'string' || typeof remedy !== 'string')
      return lacking('mermaidVerdicts()', 'failure')
    return { fails: { message, remedy }, line }
  }
  const verdict = verdictRead(member(v, 'verdict'))
  return verdict === undefined ? lacking('mermaidVerdicts()', 'verdict') : { verdict, line }
}

/**
 * eess-mermaid's outcome table over what Mermaid threw on each block (finding 5956, E25): each text
 * with the fact the worker posted of it, read by the engine into its verdict, or the failure the
 * parser throws for it, and the block line of its syntax error (what the line canary reads).
 */
export function nativeVerdicts(
  texts: readonly string[],
  facts: readonly object[],
): NativeVerdict[] {
  const said = nativeAskRead(ASKER, 'mermaidVerdicts()', {
    op: 'function',
    name: 'mermaidVerdicts',
    texts,
    facts,
  })
  if (typeof said['refused'] === 'string')
    return refuseJavaScript('mermaidVerdicts()', said['refused'])
  const value = said['value']
  if (!Array.isArray(value) || value.length !== texts.length)
    return lacking('mermaidVerdicts()', 'verdict for each block')
  return value.map(nativeVerdictOf)
}

/** A builder records how it was made: `classes(project)`, the plan's head. */
export function recordBuilder(builder: object, project: ArchProject): void {
  nativeRecordHead(builder, 'classes', FROM, [project])
}

/** A builder's project: a diagram's `source` and its tree (`ast`, read when it is asked for). */
function isProject(v: unknown): v is ArchProject {
  return isRecord(v) && typeof v['source'] === 'string' && 'ast' in v
}

/** Every rule of a `classes()` builder, the kernel's over the project's classes (the engine's answer, a decline, or the adopter's error). */
const rules = nativeElementRules<ArchClass>(ASKER, 'a class this diagram')

/** A project's classes as eess makes them, once per project. */
const classesByProject = new WeakMap<ArchProject, ArchClass[]>()
function classesOf(project: ArchProject): ArchClass[] {
  let classes = classesByProject.get(project)
  if (classes === undefined) {
    classes = nativeCollectClasses(project)
    classesByProject.set(project, classes)
  }
  return classes
}

/** The classes of the builder's project, read when the engine asks; a builder with no project is refused under `subject`. */
function projectClasses(builder: object, subject: string): () => ArchClass[] {
  const held = member(builder, 'project')
  const project = isProject(held) ? held : lacking(subject, 'project')
  return () => classesOf(project)
}

/** `.select({ label, identify })`, answered by the engine: the project's own classes it admits. */
export function nativeSelect(
  builder: object,
  project: ArchProject,
  opts: { label: string; identify: (element: ArchClass) => ElementInfo },
): Selection<ArchClass> {
  return rules.select(builder, () => classesOf(project), opts)
}

/** `describeRule()`, answered by the engine from the builder's plan (finding 6053): the kernel's `RuleDescription`. */
export function nativeDescribe(builder: object) {
  return rules.describe(builder)
}

/** The builders this dialect's engine judges: registered by the builder module. */
export function registerClassRules(owns: (builder: object) => boolean): void {
  registerNativeCollector(owns, (builder) =>
    rules.collect(builder, (subject) => projectClasses(builder, subject)),
  )
}
