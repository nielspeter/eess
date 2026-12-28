/**
 * Holds a site to its backend's API contract: the file (here `openapi.json`) that lists the
 * operations the backend offers. The backend's code is never read, so it can be in any language.
 *
 * Copy this file into the site's folder, name your own contract file, `tsconfig.json` and client
 * object, and run it there: `npx @nielspeter/eess-ts check api-contract.rules.ts`. The guide's
 * section "Hold a site to its backend's API contract" (docs/crossvalidate.md) says what it catches
 * and what it does not.
 */
import { readFileSync } from 'node:fs'
import {
  calls,
  createViolation,
  defineCondition,
  modules,
  project,
  type ArchCall,
} from '@nielspeter/eess-ts'
import { correspondence } from '@nielspeter/eess-crossvalidate/md-ts'

const CONTRACT = 'openapi.json'
const CLIENT = 'api'
const METHODS = ['get', 'put', 'post', 'delete', 'options', 'head', 'patch', 'trace']

// The path a call writes, with {} for each parameter and without its query. Undefined where the
// call does not write the whole path.
function pathOf(call: ArchCall): string | undefined {
  const [argument] = call.getArguments()
  const kind = argument?.getKindName()
  const text = argument?.getText().slice(1, -1) ?? ''
  if (kind === 'StringLiteral' || kind === 'NoSubstitutionTemplateLiteral') {
    return text.split('?')[0]
  }
  if (kind !== 'TemplateExpression') return undefined
  const path = text.replace(/(?<=\/)\$\{[^{}]*\}(?=[/?]|$)/g, '{}').split('?')[0]
  return path?.includes('${') ? undefined : path
}

// A call whose path cannot be read is named as that, which no operation matches, so it is a
// finding. Never leave such a call out: nobody would hear of it.
function nameOf(call: ArchCall): string {
  const method = call.getMethodName()?.toUpperCase()
  const written = call.getArguments()[0]?.getText()
  return `${method} ${pathOf(call) ?? `(this path cannot be read: ${written})`}`
}

function operationsOf(file: string): { name: string; file: string }[] {
  const contract: { paths?: Record<string, Record<string, unknown>> } = JSON.parse(
    readFileSync(file, 'utf8'),
  )
  return Object.entries(contract.paths ?? {}).flatMap(([path, item]) =>
    Object.keys(item)
      .filter((key) => METHODS.includes(key))
      .map((method) => ({ name: `${method.toUpperCase()} ${path}`, file })),
  )
}

// The calls are found by the client's name. True where that name is called, as in api.get(…), where
// it is only given (by an import, a declaration, a parameter, a key), and in a type or a comment.
// Any other use can hide a call.
const GIVEN =
  /^(ImportClause|Parameter|VariableDeclaration|PropertyAssignment|PropertySignature|EnumMember|JsxAttribute) /
type Node = ReturnType<ArchCall['getArguments']>[number]
function keepsTheName(name: Node): boolean {
  const parent = name.getParent()
  const call = parent?.getParent()
  const kinds = `${parent?.getKindName()} in ${call?.getKindName()}`
  const leads = (node?: Node) => node?.getStart() === name.getStart()
  if (kinds === 'PropertyAccessExpression in CallExpression') return leads(call)
  if (GIVEN.test(kinds)) return leads(parent)
  if (/^(ImportSpecifier|ExportSpecifier|BindingElement) /.test(kinds)) {
    return parent?.getText() === name.getText()
  }
  return /^(JSDoc|TypeQuery)/.test(kinds)
}

const site = project('tsconfig.json')
const sides = {
  left: calls(site)
    .that()
    .onObject(CLIENT)
    .select({
      label: 'call of the site',
      identify: (call) => ({
        name: nameOf(call),
        file: call.getSourceFile().getFilePath(),
        line: call.getNode().getStartLineNumber(),
      }),
    }),
  right: {
    label: 'operation of the contract',
    elements: operationsOf(CONTRACT),
    identify: (operation: { name: string; file: string }) => operation,
  },
  keyBy: {
    left: nameOf,
    right: (operation: { name: string }) => operation.name.replace(/\{[^{}]*\}/g, '{}'),
  },
}

export default [
  correspondence(sides)
    .should()
    .beComplete({ direction: 'left-to-right' })
    .expectNonEmpty() // without it, a rule that finds no call at all passes
    .rule({
      id: 'shop/calls-are-in-the-contract',
      because:
        'a call the contract does not list fails when the site runs, and nothing says so before',
      suggestion: `Call an operation ${CONTRACT} lists. A path that cannot be read: write it whole in the call, as one text or as a template whose parameters stand between slashes.`,
    }),

  // What keeps the rule above honest: it sees no call that is not written api.get(…).
  modules(site)
    .should()
    .satisfy(
      defineCondition(`use ${CLIENT} only as ${CLIENT}.<method>(…)`, (files, context) =>
        files
          .filter((file) => file.getFullText().includes(CLIENT))
          .flatMap((file) => file.getDescendants())
          .filter((node) => node.getKindName() === 'Identifier' && node.getText() === CLIENT)
          .filter((name) => !keepsTheName(name))
          .map((name) => createViolation(name, `this use is not ${CLIENT}.<method>(…)`, context)),
      ),
    )
    .rule({
      id: 'shop/the-client-is-called-by-its-name',
      because: 'a call made on the client in another form is held to no contract, in silence',
      suggestion: `Import ${CLIENT} under its own name and call it where it is used: ${CLIENT}.get('/orders'). Something else called ${CLIENT}: give it another name. A use that hides no call: write \`// eess-exclude shop/the-client-is-called-by-its-name: <reason>\` above it.`,
    }),

  // An option, for a site that is the only caller: every operation has a call.
  correspondence(sides)
    .should()
    .beComplete({ direction: 'right-to-left' })
    .expectNonEmpty()
    .excluding('GET /health') // the load balancer calls it
    .expectAllExcluded() // the exclusions above may be all this rule finds
    .rule({
      id: 'shop/operations-have-a-call',
      because: 'an operation nobody calls is kept, tested and secured for nothing',
      suggestion:
        'Call it, take it out of the service, or name it in .excluding() with its caller.',
    }),
]
