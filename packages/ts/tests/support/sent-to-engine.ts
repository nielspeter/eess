import { createRequire } from 'node:module'

/**
 * Every request the library's engines are handed while `run` runs, each with the texts handed beside
 * it (`judgeTexts*`), one string a request: each `judge*` method of the binding's `Engine` wrapped
 * for the run, its answer unchanged (bug 0704). `run` must finish before it returns: a promise it
 * returned would end the watch at its first `await`, so it is refused.
 */
export function sentDuring(run: () => unknown): string[] {
  const loaded: unknown = createRequire(import.meta.url)('@nielspeter/eess-binding')
  const engine: unknown = Reflect.get(Object(loaded), 'Engine')
  const proto: unknown = Reflect.get(Object(engine), 'prototype')
  const sent: string[] = []
  const methods = ['judge', 'judgeWith', 'judgeTexts', 'judgeTextsWith', 'judgeAsync']
  const kept = methods.map((m): [string, unknown] => [m, Reflect.get(Object(proto), m)])
  for (const [m, original] of kept) {
    if (typeof original !== 'function') continue
    Reflect.set(Object(proto), m, function (this: unknown, ...args: unknown[]): unknown {
      const beside = Array.isArray(args[1]) ? args[1].filter((t) => typeof t === 'string') : []
      if (typeof args[0] === 'string') sent.push([args[0], ...beside].join('\n'))
      const answer: unknown = Reflect.apply(original, this, args)
      return answer
    })
  }
  try {
    const ran = run()
    if (typeof ran === 'object' && ran !== null && typeof Reflect.get(ran, 'then') === 'function')
      throw new Error(
        'sentDuring: run returned a promise; what it sends after an await is not seen',
      )
  } finally {
    for (const [m, original] of kept) Reflect.set(Object(proto), m, original)
  }
  return sent
}

/**
 * Every answer the library's engines give while `run` runs, one string an answer, as the binding's
 * `Engine` hands it back: each `judge*` method wrapped for the run, as {@link sentDuring} wraps them
 * (bug 0705). `run` must finish before it returns.
 */
export function answeredDuring(run: () => unknown): string[] {
  const loaded: unknown = createRequire(import.meta.url)('@nielspeter/eess-binding')
  const engine: unknown = Reflect.get(Object(loaded), 'Engine')
  const proto: unknown = Reflect.get(Object(engine), 'prototype')
  const answered: string[] = []
  const methods = ['judge', 'judgeWith', 'judgeTexts', 'judgeTextsWith']
  const kept = methods.map((m): [string, unknown] => [m, Reflect.get(Object(proto), m)])
  for (const [m, original] of kept) {
    if (typeof original !== 'function') continue
    Reflect.set(Object(proto), m, function (this: unknown, ...args: unknown[]): unknown {
      const answer: unknown = Reflect.apply(original, this, args)
      if (typeof answer === 'string') answered.push(answer)
      return answer
    })
  }
  try {
    const ran = run()
    if (typeof ran === 'object' && ran !== null && typeof Reflect.get(ran, 'then') === 'function')
      throw new Error(
        'answeredDuring: run returned a promise; what it is answered after an await is not seen',
      )
  } finally {
    for (const [m, original] of kept) Reflect.set(Object(proto), m, original)
  }
  return answered
}
