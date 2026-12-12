/**
 * Every edge-carrying form, classified — plan 0071 test-inventory items 4, 5, 6,
 * 8 and 16.
 *
 * Asserted as **one explicit expected list with the deliberate absences in it**,
 * not as a set of spot checks. A spot-checking suite cannot distinguish "this
 * form is correctly not an edge" from "we forgot this form exists", and five of
 * the 20 rows in §1's table are absences.
 *
 * The fixture's line numbers are part of the assertion, which is why it carries a
 * **multi-line form of every kind**: statement and literal lines differ for
 * `import` (28 vs 30), `reexport` (31 vs 33), `dynamic` (34 vs 35) and
 * `type-expression` (37 vs 38), so `line = literal.getStartLineNumber()` passes
 * every single-line test in this file and fails four of these.
 */
import { describe, it, expect } from 'vitest'
import path from 'node:path'
import { Node, Project } from 'ts-morph'

const fixtureRoot = path.join(import.meta.dirname, '../fixtures/module-edge-forms')
const project = new Project({ tsConfigFilePath: path.join(fixtureRoot, 'tsconfig.json') })

describe('the fixture still carries the property it is asserted for', () => {
  /**
   * The multi-line forms are the ONLY thing distinguishing a statement/carrier line
   * from a literal line, and they are one `prettier --write` away from being gone.
   *
   * `.prettierignore` holds that today — measured, and it works. But if the fixture
   * were ever collapsed, the 24-row expected list above becomes byte-identical under
   * both `line` derivations, and the cheapest way to make a 24-row line diff green is
   * to regenerate the list — after which `line = literal.getStartLineNumber()` passes
   * everything.
   *
   * So this derives the property from the fixture instead of restating line numbers:
   * a regenerated expected list cannot satisfy it.
   */
  it('has a form of every kind whose carrier line differs from its literal line', () => {
    const sourceFile = project.getSourceFileOrThrow('forms.ts')
    const moved = new Set<string>()
    for (const literal of sourceFile.getImportStringLiterals()) {
      const carrier = literal.getFirstAncestor(
        (a) =>
          Node.isImportDeclaration(a) ||
          Node.isExportDeclaration(a) ||
          Node.isImportEqualsDeclaration(a) ||
          Node.isCallExpression(a) ||
          Node.isImportTypeNode(a),
      )
      if (carrier !== undefined && carrier.getStartLineNumber() !== literal.getStartLineNumber()) {
        moved.add(carrier.getKindName())
      }
    }
    // One per kind. `getKindName()` says `ImportType` where the ts-morph guard is
    // `isImportTypeNode` — asserted as the kind name, not the guard name. If a
    // formatter collapses the fixture this list shrinks and names the cause.
    expect([...moved].sort()).toEqual([
      'CallExpression',
      'ExportDeclaration',
      'ImportDeclaration',
      'ImportType',
    ])
  })
})
