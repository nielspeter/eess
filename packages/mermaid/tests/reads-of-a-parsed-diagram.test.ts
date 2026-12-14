// Bug 0708: a diagram's first read asks the engine for every read of its grammar at once, kept with
// its tree, so a later read asks nothing; a parse asks for no read; each read hands back its own
// copy, as 0.10.0 built fresh arrays.
import { describe, expect, it } from 'vitest'
import {
  collectClasses,
  collectEntities,
  collectErRelationships,
  collectRelationships,
  diagram,
  parseClassDiagram,
  parseDirectives,
  parseErDiagram,
  validateReferences,
} from '../src/index.js'
import { sentDuring } from './support/sent-to-engine.js'

const CLASS = `%%{init: {'theme':'dark'}}%%
classDiagram
Foo <|-- Bar : extends
class Foo {
  +int x
}
<<service>> Foo
Baz --> Qux
`
const ER = `erDiagram
CUSTOMER ||--o{ ORDER : places
CUSTOMER {
  string name PK
}
`

describe('reads of a parsed diagram (bug 0708)', () => {
  it("a class diagram's reads ask the engine once, and a parse asks for none", () => {
    const parsed = sentDuring(() => parseClassDiagram(CLASS))
    expect(parsed).toHaveLength(1)
    const tree = parseClassDiagram(CLASS)
    const sent = sentDuring(() => {
      expect(parseDirectives(tree).directives).toEqual([])
      expect(validateReferences(tree).length).toBeGreaterThan(0)
      expect(validateReferences(tree).length).toBeGreaterThan(0)
    })
    expect(sent).toHaveLength(1)
  })

  it("a project's reads ask the engine once its tree is read, and parse nothing before", () => {
    const fresh = diagram(CLASS)
    expect(sentDuring(() => collectRelationships(fresh))).toHaveLength(1)
    const project = diagram(CLASS)
    expect(project.ast.classes.length).toBeGreaterThan(0)
    const sent = sentDuring(() => {
      expect(collectClasses(project).map((c) => c.name)).toEqual(['Foo'])
      expect(collectRelationships(project)).toHaveLength(2)
      expect(collectClasses(project)).toHaveLength(1)
    })
    expect(sent).toHaveLength(1)
  })

  it("an ER diagram's reads ask the engine once", () => {
    const tree = parseErDiagram(ER)
    const sent = sentDuring(() => {
      expect(collectEntities(tree).length).toBeGreaterThan(0)
      expect(collectErRelationships(tree)).toHaveLength(1)
      expect(collectEntities(tree).length).toBeGreaterThan(0)
    })
    expect(sent).toHaveLength(1)
  })

  it('each read hands back its own copy', () => {
    const tree = parseErDiagram(ER)
    const first = collectEntities(tree)
    first.length = 0
    expect(collectEntities(tree).length).toBeGreaterThan(0)
  })
})
