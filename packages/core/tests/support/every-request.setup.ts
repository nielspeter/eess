/**
 * Every request a package's tests send says which form of the answers its host reads (`answers`;
 * ADR-025 clause 3, plan 1203). Each Node package's `vitest.config.ts` names this file among its
 * `setupFiles`, so that its whole suite is the check: a request the library's handle is asked with no
 * number fails the test that sent it, whichever dialect, operation and door it went by. What a process
 * the test starts sends is not seen.
 */
import { createRequire } from 'node:module'
import { afterAll, afterEach } from 'vitest'

/** How a host writes the head of a request: its format, whose engine is asked, and the form it reads. */
const HEAD = /^\{"version":"[^"]*","dialect":"([^"]*)"(?:,"answers":(\d+))?/

/** The requests that said no form, each by its head, since they were last taken. */
const sayingNone: string[] = []

/** What the net caught, taken from it: asked by the test that holds the net itself to see one. */
export function takeSayingNone(): string[] {
  return sayingNone.splice(0)
}

function watch(): void {
  const loaded: unknown = createRequire(import.meta.url)('@nielspeter/eess-binding')
  const engine: unknown = Reflect.get(Object(loaded), 'Engine')
  const handle = watchWays(Reflect.get(Object(engine), 'prototype'))
  if (!handle.includes('judge') || !handle.includes('judgeWith')) {
    throw new Error(`the library's handle is asked by ${handle.join(', ')}, which this watches`)
  }
  watchWays(loaded)
}

/** Watches every way `asked` has to be asked, `judge` and what begins with it; answers their names. */
function watchWays(asked: unknown): string[] {
  const watched: string[] = []
  for (const name of Object.getOwnPropertyNames(Object(asked))) {
    if (!name.startsWith('judge')) continue
    const own: unknown = Reflect.get(Object(asked), name)
    if (typeof own !== 'function') continue
    const set = Reflect.set(
      Object(asked),
      name,
      function (this: unknown, ...args: unknown[]): unknown {
        const text = String(args[0])
        const form = Number(HEAD.exec(text)?.[2])
        if (!(form >= 1)) sayingNone.push(text.slice(0, 160))
        const answer: unknown = Reflect.apply(own, this, args)
        return answer
      },
    )
    if (!set) throw new Error(`every-request.setup.ts cannot watch ${name} of the library`)
    watched.push(name)
  }
  return watched
}

function said(): void {
  const without = new Set(takeSayingNone())
  if (without.size > 0) {
    throw new Error(
      `sent without the form of the answers the host reads (\`answers\`):\n${[...without].join('\n')}`,
    )
  }
}

watch()
afterEach(said)
// A release made as an object is collected can come after the last test.
afterAll(said)
