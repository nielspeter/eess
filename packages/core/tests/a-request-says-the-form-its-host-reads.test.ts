// Plan 1203: each request says which form of its dialect's answers its host reads (`answers`; ADR-025
// clause 3). A dialect's package released before that names its dialect alone and sends no number, which
// is how an engine knows it: the kernel under it never says one for it. That the hosts all send theirs
// is seen by every suite's own requests (`support/every-request.setup.ts`), which is held here to see
// one that does not.
import { globSync } from 'node:fs'
import { createRequire } from 'node:module'
import path from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { describe, expect, it } from 'vitest'
import { askRead, askWithHost, bareAsk, currentHandle, KERNEL } from '../src/native-seam.js'
import { takeSayingNone } from './support/every-request.setup.js'

const asking = { op: 'call', function: 'UNSUPPRESSABLE', args: [] }

const packages = fileURLToPath(new URL('../../', import.meta.url))
const net = fileURLToPath(new URL('./support/every-request.setup.ts', import.meta.url))

/** The files a suite runs first, by their paths, as its configuration names them. */
async function setupFilesOf(file: string): Promise<string[]> {
  const loaded: unknown = await import(pathToFileURL(file).href)
  const test: unknown = Reflect.get(Object(Reflect.get(Object(loaded), 'default')), 'test')
  const named: unknown = Reflect.get(Object(test), 'setupFiles')
  return [named].flat().map((name) => path.resolve(path.dirname(file), String(name)))
}

/** The heads of the requests sent while `run` runs that say no form. */
function without(run: () => unknown): string[] {
  takeSayingNone()
  run()
  return takeSayingNone()
}

describe('a request says which form of the answers its host reads', () => {
  it('names the form its asker reads, whichever door it goes by', () => {
    expect(
      without(() => {
        askRead(KERNEL, 'a constant', asking)
        bareAsk(currentHandle(), KERNEL, asking)
        askWithHost(KERNEL, 'a constant', asking, () => ({}))
      }),
    ).toEqual([])
  })

  it('says none for a dialect released before the number, which names its dialect alone', () => {
    const sent = without(() => {
      const read: unknown = Reflect.apply(askRead, undefined, ['eess', 'a constant', asking])
      const bare: unknown = Reflect.apply(bareAsk, undefined, [currentHandle(), 'eess', asking])
      expect([read, bare]).toEqual([
        askRead(KERNEL, 'a constant', asking),
        bareAsk(currentHandle(), KERNEL, asking),
      ])
    })
    expect(sent).toHaveLength(2)
    for (const head of sent) expect(head).toMatch(/^\{"version":"eess-plan\/1","dialect":"eess",/)
    for (const head of sent) expect(head).not.toContain('answers')
  })

  it('is watched in the suite of every Node package, and by each way the library is asked', async () => {
    const suites = globSync('*/vitest*.config.ts', { cwd: packages }).sort()
    expect(suites.length).toBeGreaterThanOrEqual(7)
    for (const suite of suites) {
      expect(await setupFilesOf(path.join(packages, suite)), suite).toContain(net)
    }
    const loaded: unknown = createRequire(import.meta.url)('@nielspeter/eess-binding')
    const judge: unknown = Reflect.get(Object(loaded), 'judge')
    if (typeof judge !== 'function') throw new Error('the library has no judge of its own')
    const request = JSON.stringify({ version: 'eess-plan/1', dialect: 'eess', ...asking })
    expect(without(() => Reflect.apply(judge, undefined, [request]))).toHaveLength(1)
  })
})
