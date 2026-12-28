/**
 * Holds a site to its backend's API contract: the file (here `openapi.json`) that lists the
 * operations the backend offers. The backend's code is never read, so it can be in any language.
 *
 * Copy this file into the site's folder, name your own contract file, `tsconfig.json` and client
 * object, and run `npx eess-ts check api-contract.rules.ts` there. The guide's section "Hold a site
 * to its backend's API contract" (docs/crossvalidate.md) says what it catches and what it does not.
 */
import { readFileSync } from 'node:fs'
import { calls, project, type ArchCall } from '@nielspeter/eess-ts'
import { correspondence } from '@nielspeter/eess-crossvalidate/md-ts'

const CONTRACT = 'openapi.json'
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

// Every call gets a name. One whose path cannot be read is named as that, which no operation
// matches, so it is a finding. Never leave such a call out: nobody would hear of it.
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

const sides = {
  left: calls(project('tsconfig.json'))
    .that()
    .onObject('api')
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
