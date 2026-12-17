import { describe, it, expect } from 'vitest'
import { createRequire } from 'node:module'
import fs from 'node:fs'
import path from 'node:path'
import ts from 'typescript'
import * as tsMorph from 'ts-morph'
import { NodeView } from '../../src/native-view.js'
import { TypeView, SymbolView } from '../../src/native-checker.js'

/**
 * Bug 0734, ADR-025 clause 6 as amended: every enum value that crosses the native view is written in
 * the numbering of the adopter's ts-morph. This reads ts-morph's own declarations for every member
 * whose return or parameter type names a TypeScript enum (or `CompilerOptions`, which holds them),
 * keeps those the view answers, and holds them to the list of members the view routes through its
 * numbering (`native-typescript.ts`). A view that starts answering another enum-typed member fails
 * here until it is routed and listed; a listed member the view stops answering fails too.
 *
 * Kinds (`SyntaxKind`) a node member takes or answers are the view's kind table by construction (its
 * file's `kinds`, the adopter's numbering): they are listed apart, as members, not one by one.
 *
 * Its reach (bug 0734): enums by their declared names, one level deep, and the answered methods of the
 * comment range and the project view read from their source text. It does not see a member that
 * returns an object holding an enum (a diagnostic's category), one of ts-morph's own numeric enums
 * (`StructureKind`), a getter or a method reference, nor a node member that maps a kind through the
 * working directory's table. Enumerating the real objects would close that.
 */

/** The enum-valued members the view answers, each routed: `<view>.<member>: <enums>`. */
const ROUTED = [
  'CommentRange.getKind: CommentKind',
  'Project.getCompilerOptions: CompilerOptions',
  'Symbol.getFlags: SymbolFlags',
  'Symbol.hasFlags: SymbolFlags',
  'Type.getFlags: TypeFlags',
  'Type.getObjectFlags: ObjectFlags',
  'Type.getText: TypeFormatFlags',
]

const require = createRequire(import.meta.url)
const DTS = path.join(path.dirname(require.resolve('ts-morph')), '..', 'lib', 'ts-morph.d.ts')

/** Every numeric enum TypeScript exports, by name, `CompilerOptions` (which holds them) and `CommentKind` (two of `SyntaxKind`'s). */
function enumNames(): Set<string> {
  const names = new Set<string>(['CompilerOptions', 'CommentKind'])
  for (const [k, v] of Object.entries(ts)) {
    if (typeof v !== 'object' || v === null || Array.isArray(v)) continue
    const values = Object.values(v)
    if (values.length > 0 && values.every((x) => typeof x === 'number' || typeof x === 'string'))
      if (values.some((x) => typeof x === 'number')) names.add(k)
  }
  return names
}

/** The enums a member's declared types name (its type, its parameters' and its type parameters' constraints). */
function enumsOf(member: ts.Node, enums: Set<string>): Set<string> {
  const found = new Set<string>()
  const visit = (n: ts.Node): void => {
    if (ts.isTypeReferenceNode(n)) {
      // `ts.TypeFlags`, `ObjectFlags.Class`: any part of the name that names an enum.
      const parts: string[] = []
      for (let q: ts.EntityName = n.typeName; ; q = q.left) {
        if (ts.isIdentifier(q)) {
          parts.push(q.text)
          break
        }
        parts.push(q.right.text)
      }
      for (const part of parts) if (enums.has(part)) found.add(part)
    }
    ts.forEachChild(n, visit)
  }
  if (ts.isMethodDeclaration(member) || ts.isMethodSignature(member)) {
    // `getDescendantsOfKind<TKind extends SyntaxKind>(kind: TKind)`: a type parameter's constraint too.
    for (const t of member.typeParameters ?? []) if (t.constraint !== undefined) visit(t.constraint)
    if (member.type !== undefined) visit(member.type)
    for (const p of member.parameters) if (p.type !== undefined) visit(p.type)
  } else if (
    (ts.isPropertyDeclaration(member) || ts.isPropertySignature(member)) &&
    member.type !== undefined
  ) {
    visit(member.type)
  } else if (ts.isGetAccessorDeclaration(member) && member.type !== undefined) {
    visit(member.type)
  }
  return found
}

/** ts-morph's declarations, by the class or interface, each member's enums. */
function declared(): Map<string, Map<string, Set<string>>> {
  const enums = enumNames()
  const file = ts.createSourceFile(DTS, fs.readFileSync(DTS, 'utf8'), ts.ScriptTarget.Latest, true)
  const out = new Map<string, Map<string, Set<string>>>()
  for (const s of file.statements) {
    if (!(ts.isClassDeclaration(s) || ts.isInterfaceDeclaration(s)) || s.name === undefined)
      continue
    const members = out.get(s.name.text) ?? new Map<string, Set<string>>()
    for (const m of s.members) {
      if (m.name === undefined || !ts.isIdentifier(m.name)) continue
      const e = enumsOf(m, enums)
      if (e.size > 0) members.set(m.name.text, new Set([...(members.get(m.name.text) ?? []), ...e]))
    }
    out.set(s.name.text, members)
  }
  return out
}

/** The names of ts-morph's node classes and of the interfaces its node mixins declare. */
function nodeDeclarations(): Set<string> {
  const names = new Set<string>()
  for (const [k, v] of Object.entries(tsMorph))
    if (typeof v === 'function' && (v === tsMorph.Node || v.prototype instanceof tsMorph.Node))
      names.add(k)
  const text = fs.readFileSync(DTS, 'utf8')
  for (const m of text.matchAll(/^export declare function (\w+)<T extends Constructor</gm))
    if (m[1] !== undefined) names.add(m[1])
  return names
}

/** The methods an object answers, along its prototype chain. */
function answered(proto: object | null): Set<string> {
  const names = new Set<string>()
  let p: object | null = proto
  while (p !== null && p !== Object.prototype) {
    for (const n of Object.getOwnPropertyNames(p)) {
      const v: unknown = Reflect.get(p, n)
      if (n !== 'constructor' && typeof v === 'function') names.add(n)
    }
    const next: unknown = Object.getPrototypeOf(p)
    p = typeof next === 'object' ? next : null
  }
  return names
}

/** The comment range view's and the project view's answered methods, read from a real view. */
function viewsOfAFile(): { comment: Set<string>; project: Set<string> } {
  const source = fs.readFileSync(
    path.join(import.meta.dirname, '..', '..', 'src', 'native-view.ts'),
    'utf8',
  )
  const comment = new Set<string>()
  const start = source.indexOf('class CommentRangeView ')
  const end = source.indexOf('\n}\n', start)
  for (const m of source.slice(start, end).matchAll(/^ {2}(\w+)\(/gm))
    if (m[1] !== undefined) comment.add(m[1])
  const project = new Set<string>()
  const answers = source.indexOf('class ProjectView {')
  const body = source.slice(answers, source.indexOf('\n}\n', answers))
  for (const m of body.matchAll(/^ {4}readonly (\w+): \(/gm))
    if (m[1] !== undefined) project.add(m[1])
  return { comment, project }
}

describe('every enum value the view answers is in the numbering of the adopter ts-morph (bug 0734)', () => {
  it('the view answers exactly the routed enum-typed members of ts-morph', () => {
    const byDeclaration = declared()
    const nodes = nodeDeclarations()
    const views = viewsOfAFile()
    const sides: [string, (d: string) => boolean, Set<string>][] = [
      ['Type', (d) => d === 'Type', answered(TypeView.prototype)],
      ['Symbol', (d) => d === 'Symbol', answered(SymbolView.prototype)],
      ['CommentRange', (d) => d === 'CommentRange', views.comment],
      ['Project', (d) => d === 'Project', views.project],
      ['Node', (d) => nodes.has(d), answered(NodeView.prototype)],
    ]
    const found: string[] = []
    const kindMembers: string[] = []
    for (const [side, ofSide, answers] of sides) {
      const enumsByMember = new Map<string, Set<string>>()
      for (const [d, members] of byDeclaration)
        if (ofSide(d))
          for (const [m, e] of members)
            enumsByMember.set(m, new Set([...(enumsByMember.get(m) ?? []), ...e]))
      for (const [m, e] of enumsByMember) {
        if (!answers.has(m)) continue
        const others = [...e].filter((x) => x !== 'SyntaxKind' || side !== 'Node').sort()
        if (others.length > 0) found.push(`${side}.${m}: ${others.join(', ')}`)
        else kindMembers.push(m)
      }
    }
    expect(found.sort()).toEqual(ROUTED)
    // The node members that take or answer kinds, numbered by the view's kind table.
    expect(kindMembers).toContain('getKind')
    expect(kindMembers).toContain('getDescendantsOfKind')
    expect(kindMembers.length).toBeGreaterThan(10)
  })
})
