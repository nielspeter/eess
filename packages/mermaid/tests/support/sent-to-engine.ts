import { createRequire } from 'node:module'

/**
 * Every request text the library's engines are handed while `run` runs: each `judge*` method of the
 * binding's `Engine` wrapped for the run, its answer unchanged (bugs 0704, 0705 and 0708).
 */
export function sentDuring(run: () => void): string[] {
  const loaded: unknown = createRequire(import.meta.url)('@nielspeter/eess-binding')
  const engine: unknown = Reflect.get(Object(loaded), 'Engine')
  const proto: unknown = Reflect.get(Object(engine), 'prototype')
  const sent: string[] = []
  const methods = ['judge', 'judgeWith', 'judgeTexts', 'judgeTextsWith', 'judgeAsync']
  const kept = methods.map((m): [string, unknown] => [m, Reflect.get(Object(proto), m)])
  for (const [m, original] of kept) {
    if (typeof original !== 'function') continue
    Reflect.set(Object(proto), m, function (this: unknown, ...args: unknown[]): unknown {
      if (typeof args[0] === 'string') sent.push(args[0])
      const answer: unknown = Reflect.apply(original, this, args)
      return answer
    })
  }
  try {
    run()
  } finally {
    for (const [m, original] of kept) Reflect.set(Object(proto), m, original)
  }
  return sent
}
