/**
 * eess-md's exported functions a caller calls outside a rule, answered by eess-md-native (finding
 * 5209; ADR-025 clause 4): each function is its call, recorded as a rule's step is and judged by the
 * engine (`{"op": "judge", "kind": "call"}`), so nothing reads or judges in JavaScript. A corpus, a
 * document or a tree the engine read is named in the call, never sent; the caller's own functions
 * are called back. The engine's refusal is thrown as eess-md throws it; a call it does not answer
 * fails by its reason (clause 5).
 *
 * `native-collect.ts` registers the asking when it loads: it plans a call as it plans a rule.
 */
let asking: ((name: string, args: readonly unknown[]) => unknown) | undefined

/** `native-collect.ts`'s asking, registered when it loads. */
export function registerNativeCall(ask: (name: string, args: readonly unknown[]) => unknown): void {
  asking = ask
}

/** `name(...args)`, one of eess-md's exported functions, answered by the engine. */
export function nativeCall(name: string, args: readonly unknown[]): unknown {
  if (asking === undefined)
    throw new TypeError(`eess-md: ${name}() was called before eess-md's seam loaded`)
  return asking(name, args)
}
