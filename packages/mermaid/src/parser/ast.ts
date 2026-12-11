/**
 * The trees `parseClassDiagram` and `parseErDiagram` hand back, as data (ADR-025, finding 4591 of the
 * speed workspace): every member a user reads of the nodes eess's grammars made, in the grammar's
 * order, `$type` first. eess-mermaid-native parses; a reference is its text (`$refText`) and nothing
 * resolves it. The grammar's own members (`$container`, `$cstNode`, `$document`, a reference's
 * `ref`) are not part of the data.
 */

/** A reference to a class, as written. */
interface Reference {
  readonly $refText: string
}

type Arrow = '*--' | '--' | '-->' | '--|>' | '..>' | '..|>' | '<|--' | '<|..' | 'o--'
type Visibility = '#' | '+' | '-' | '~'
type ErKey = 'FK' | 'PK' | 'UK'

export interface ClassDef {
  readonly $type: 'ClassDef'
  members: Array<ClassMember>
  name: string
  stereotypes: Array<StereotypeMarker>
}

interface ClassMember {
  readonly $type: 'ClassMember'
  abstract: boolean
  method: boolean
  name: string
  params: Array<Param>
  returnType?: string
  static: boolean
  type?: string
  visibility?: Visibility
}

export interface Diagram {
  readonly $type: 'Diagram'
  classes: Array<ClassDef>
  directives: Array<Directive>
  notes: Array<Note>
  relationships: Array<Relationship>
  stereotypeAssignments: Array<StereotypeAssignment>
}

interface Directive {
  readonly $type: 'Directive'
  text: string
}

interface ErAttribute {
  readonly $type: 'ErAttribute'
  comment?: string
  keys: Array<ErKey>
  name: string
  type: string
}

export interface ErDiagram {
  readonly $type: 'ErDiagram'
  entities: Array<ErEntityDef>
  notes: Array<ErNote>
  relationships: Array<ErRelationship>
}

interface ErEntityDef {
  readonly $type: 'ErEntityDef'
  attributes: Array<ErAttribute>
  name: string
}

interface ErNote {
  readonly $type: 'ErNote'
  target?: string
  text: string
}

interface ErRelationship {
  readonly $type: 'ErRelationship'
  cardinality: string
  label?: string
  lhs: string
  rhs: string
}

interface Note {
  readonly $type: 'Note'
  target?: Reference
  text: string
}

interface Param {
  readonly $type: 'Param'
  name: string
  type?: string
}

interface Relationship {
  readonly $type: 'Relationship'
  arrow: Arrow
  label?: string
  lhs: Reference
  lhsCard?: string
  rhs: Reference
  rhsCard?: string
}

interface StereotypeAssignment {
  readonly $type: 'StereotypeAssignment'
  classRef: Reference
  stereotype: StereotypeMarker
}

interface StereotypeMarker {
  readonly $type: 'StereotypeMarker'
  name: string
}
