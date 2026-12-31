import { afterAll, describe, expect, it } from 'vitest'
import { execFile } from 'node:child_process'
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, join } from 'node:path'
import { fileURLToPath } from 'node:url'

// `api-contract.rules.ts` is run here as its reader runs it: `npx @nielspeter/eess-ts check`, in the
// site's folder.
// `fixtures/api-contract/` is an invented shop that keeps to its contract. Each red below is that
// shop with one change, written out in its test and made in a copy.
const rules = fileURLToPath(new URL('./api-contract.rules.ts', import.meta.url))
const shop = fileURLToPath(new URL('./fixtures/api-contract', import.meta.url))
const cli = fileURLToPath(new URL('./cli/bin.js', import.meta.resolve('@nielspeter/eess-ts')))

interface Finding {
  readonly ruleId: string
  readonly element: string
  readonly file: string
  readonly line: number
  readonly message: string
}

const folder = mkdtempSync(join(tmpdir(), 'eess-api-contract-'))
afterAll(() => rmSync(folder, { recursive: true, force: true }))

/** The shop with these files written into it; `undefined` takes the file out. */
function shopWith(files: Record<string, string | undefined>): string {
  const copy = mkdtempSync(join(folder, 'shop-'))
  cpSync(shop, copy, { recursive: true })
  for (const [name, text] of Object.entries(files)) {
    if (text === undefined) rmSync(join(copy, name))
    else writeFileSync(join(copy, name), text)
  }
  return copy
}

function check(cwd: string): Promise<{ exit: number; findings: Finding[]; stderr: string }> {
  return new Promise((resolve, reject) => {
    const args = [cli, 'check', rules, '--format', 'json']
    execFile(process.execPath, args, { cwd }, (error, stdout, stderr) => {
      if (stdout === '') return reject(new Error(`the check wrote no report: ${stderr}`))
      const { violations }: { violations: Finding[] } = JSON.parse(stdout)
      resolve({ exit: error === null ? 0 : Number(error.code), findings: violations, stderr })
    })
  })
}

const found = (findings: Finding[]) =>
  findings.map((f) => `${f.ruleId} | ${basename(f.file)}:${f.line} | ${f.element}`)

describe('a site held to its API contract', { timeout: 60_000 }, () => {
  it('the guide shows this rule file as it is', () => {
    const guide = readFileSync(new URL('../docs/crossvalidate.md', import.meta.url), 'utf8')
    const text = readFileSync(rules, 'utf8')
    expect(guide).toContain(text.slice(text.indexOf('import ')))
  })

  it.concurrent(
    'green: every call is in the contract, and every operation has a call',
    async () => {
      const { exit, findings } = await check(shop)
      expect(findings).toEqual([])
      expect(exit).toBe(0)
    },
  )

  it.concurrent(
    'red: each call that is not in the contract, and each that cannot be read',
    async () => {
      const { exit, findings } = await check(
        shopWith({
          'src/more.ts': [
            `import { api } from './client'`,
            `export const returns = () => api.get('/returns')`,
            `export const cancel = (id: string) => api.delete(\`/orders/\${id}\`)`,
            `const base = '/stock'`,
            `export const levels = () => api.get(base + '/levels')`,
            `export const anything = (path: string) => api.get(path)`,
            `export const half = (rest: string) => api.get(\`/orders\${rest}\`)`,
            `export const unfilled = () => api.get('/orders/{order_id}')`,
          ].join('\n'),
        }),
      )
      const rule = 'shop/calls-are-in-the-contract'
      expect(found(findings)).toEqual([
        `${rule} | more.ts:2 | GET /returns`,
        `${rule} | more.ts:3 | DELETE /orders/{}`,
        `${rule} | more.ts:5 | GET (this path cannot be read: base + '/levels')`,
        `${rule} | more.ts:6 | GET (this path cannot be read: path)`,
        `${rule} | more.ts:7 | GET (this path cannot be read: \`/orders\${rest}\`)`,
        `${rule} | more.ts:8 | GET /orders/{order_id}`,
      ])
      expect(findings[0]?.message).toBe(
        'call of the site "GET /returns" has no matching operation of the contract',
      )
      expect(exit).toBe(1)
    },
  )

  it.concurrent('red: each use of the client that is not `api.get(…)`', async () => {
    // Every one asks for what the contract does not list, in a form the first rule does not see.
    const uses = [
      `import { api as shopApi } from './client'`,
      `export { api as other } from './client'`,
      `const { get } = api`,
      `const client = api`,
      `const { api: loaded } = await import('./client')`,
      `export const call = (method: 'get', path: string) => api[method](path)`,
      `export const quoted = () => api['get']('/returns')`,
      `export const inside = () => lib.api.get('/returns')`,
      `export class Orders { returns() { return this.api.get('/returns') } }`,
      `export const sure = () => api!.get('/returns')`,
      `export const wrapped = () => (api).get('/returns')`,
      `export const each = ['/returns'].map(api.get)`,
      `export const late = () => api.get.call(null, '/returns')`,
      `export const handed = { api }`,
      `export const passed = { api: api }`,
    ]
    // The same name, kept, so the first rule reads these calls. And uses that can hide none.
    const fine = [
      `/** @param api {@link api} */`,
      `export const given = (api: Client) => api?.get('/orders')`,
      `export const lazy = async () => { const { api } = await import('./client'); return api.get('/orders') }`,
      `export { api } from './client'`,
      `export type Client = typeof api`,
      `export interface Deps { api: Client }`,
      `export const settings = { api: '/backend' }`,
    ]
    const { exit, findings } = await check(
      shopWith({ 'src/uses.ts': [`import { api } from './client'`, ...uses, ...fine].join('\n') }),
    )
    expect(findings.map((f) => `${f.ruleId} | ${basename(f.file)}:${f.line}`)).toEqual(
      uses.map((_, i) => `shop/the-client-is-called-by-its-name | uses.ts:${i + 2}`),
    )
    expect(exit).toBe(1)
  })

  // The guide names these as limits. If one turns red, take it out of the guide's list.
  it.concurrent('green, though wrong: what neither rule sees', async () => {
    const { exit, findings } = await check(
      shopWith({
        'src/unseen.ts': [
          `import { api } from './client'`,
          `import { serverApi, useClient } from './other'`,
          `export const second = () => serverApi.get('/returns')`,
          `export const made = () => useClient().get('/returns')`,
          `export const word = (tab: string) => api.get(\`/orders/\${tab}\`)`,
        ].join('\n'),
      }),
    )
    expect(findings).toEqual([])
    expect(exit).toBe(0)
  })

  it.concurrent('red: an operation without a call', async () => {
    const contract = readFileSync(join(shop, 'openapi.json'), 'utf8')
    const { findings } = await check(
      shopWith({
        'openapi.json': contract.replace('"/health"', '"/refunds": { "get": {} }, "/health"'),
      }),
    )
    expect(found(findings)).toEqual(['shop/operations-have-a-call | openapi.json:0 | GET /refunds'])
  })

  it.concurrent(
    'red twice: a call that cannot be read leaves its operation without one',
    async () => {
      const orders = readFileSync(join(shop, 'src/orders.ts'), 'utf8')
      const { findings } = await check(
        shopWith({ 'src/orders.ts': orders.replace(`'/stock/levels'`, `'/stock' + '/levels'`) }),
      )
      expect(findings.map((f) => f.element)).toEqual([
        `GET (this path cannot be read: '/stock' + '/levels')`,
        'GET /stock/levels',
      ])
    },
  )

  it.concurrent('red: a contract file that is missing, or empty', async () => {
    const missing = await check(shopWith({ 'openapi.json': undefined }))
    expect(missing.findings.map((f) => f.message)).toEqual([
      expect.stringContaining("no such file or directory, open 'openapi.json'"),
    ])
    expect(missing.exit).toBe(1)

    const empty = await check(shopWith({ 'openapi.json': '' }))
    expect(empty.findings.map((f) => f.message)).toEqual([
      expect.stringContaining('Unexpected end of JSON input'),
    ])
    expect(empty.exit).toBe(1)
  })

  it.concurrent('red: a contract that lists no operation', async () => {
    const { exit, findings } = await check(shopWith({ 'openapi.json': '{ "paths": {} }' }))
    // Each of the site's five calls, and the other rule, which looked at nothing.
    expect(findings.map((f) => f.ruleId)).toEqual([
      ...Array.from({ length: 5 }, () => 'shop/calls-are-in-the-contract'),
      'shop/operations-have-a-call',
    ])
    expect(findings[5]?.message).toContain('examined zero units')
    expect(exit).toBe(1)
  })

  it.concurrent('red: a tsconfig.json that loads no file', async () => {
    const { exit, findings } = await check(shopWith({ 'tsconfig.json': '{ "include": ["none"] }' }))
    expect(findings[0]?.ruleId).toBe('shop/calls-are-in-the-contract')
    expect(findings[0]?.message).toContain('source loaded zero units')
    expect(exit).toBe(1)
  })

  it.concurrent('red: a rule that finds no call at all', async () => {
    const { exit, findings } = await check(shopWith({ 'src/orders.ts': 'export {}\n' }))
    expect(findings[0]?.ruleId).toBe('shop/calls-are-in-the-contract')
    expect(findings[0]?.message).toContain('examined zero units')
    expect(exit).toBe(1)
  })

  // ADR-028 clause 6 (bug 1124): an exclusion that matches nothing is a finding of the rule. The guide says so; change
  // both together.
  it.concurrent(
    'red, for the exclusion: an operation declared without a call that now has one',
    async () => {
      const { exit, findings } = await check(
        shopWith({
          'src/health.ts': `import { api } from './client'\nexport const up = () => api.get('/health')\n`,
        }),
      )
      expect(findings.map((f) => f.ruleId)).toEqual(['shop/operations-have-a-call'])
      expect(findings[0]?.message).toContain(
        "This exclusion excludes nothing: 'GET /health' matches no finding",
      )
      expect(exit).toBe(1)
    },
  )
})
