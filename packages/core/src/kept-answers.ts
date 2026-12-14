import { registerCacheReset } from './cache-registry.js'

/** What is kept for one owner: answers by key, as text; the units answered; the units asked of. */
interface Owned {
  readonly answers: Map<string, string>
  readonly answered: Set<string>
  readonly asked: Set<string>
}

/**
 * Answers the engine computed, kept with the object they are about (a held corpus) so a question
 * asked again asks the engine nothing (spike 0702's review, item 2; bug 0698). The one mechanism a
 * dialect keeps such answers with:
 *
 * - each answer is kept as the engine's text, by a key the dialect writes from the question's own
 *   data, and handed out as a fresh parse, so no two callers share an object;
 * - only an answer the engine vouches it read from the held data alone is kept (the dialect keeps
 *   nothing else), so a kept answer is the answer a call would give;
 * - answers are asked in batches of the units the owner holds (a corpus's documents), each batch at
 *   most twice the units asked less those answered ({@link KeptAnswers.batch}): a caller that asks
 *   few pays for about as many, and a pass over every unit takes O(log n) requests;
 * - they go with their owner, and with every kept answer at `clearRegisteredCaches()`.
 */
export class KeptAnswers {
  #byOwner = new WeakMap<object, Owned>()

  constructor() {
    registerCacheReset(() => {
      this.#byOwner = new WeakMap()
    })
  }

  /** What is kept for `owner`, made empty the first time it is asked of. */
  #of(owner: object): Owned {
    let owned = this.#byOwner.get(owner)
    if (owned === undefined) {
      owned = { answers: new Map(), answered: new Set(), asked: new Set() }
      this.#byOwner.set(owner, owned)
    }
    return owned
  }

  /** The answer kept for `key`, a question of `unit`, a fresh copy; `undefined` where none is. */
  get(owner: object, key: string, unit: string): unknown {
    const owned = this.#of(owner)
    owned.asked.add(unit)
    const text = owned.answers.get(key)
    if (text === undefined) return undefined
    const copy: unknown = JSON.parse(text)
    return copy
  }

  /** Whether the unit's answers were asked already: a key of it with none kept is asked singly. */
  answered(owner: object, unit: string): boolean {
    return this.#byOwner.get(owner)?.answered.has(unit) === true
  }

  /**
   * The units to ask for with `first`: those of `units` not answered yet, from `first` on in their
   * order and then from the start, at most `max(1, 2 × asked − answered)`, `asked` the units a
   * question was asked of ({@link KeptAnswers.get}): a pass in order doubles each batch; questions
   * scattered over many units ask for about as many as they asked of.
   */
  batch(owner: object, first: string, units: readonly string[]): string[] {
    const owned = this.#of(owner)
    owned.asked.add(first)
    const size = Math.max(1, 2 * owned.asked.size - owned.answered.size)
    const at = Math.max(0, units.indexOf(first))
    const order = [...units.slice(at), ...units.slice(0, at)]
    return order.filter((u) => !owned.answered.has(u)).slice(0, size)
  }

  /** Keeps the answers of `units`, each `[key, text]` the engine vouched for, and marks them answered. */
  keep(
    owner: object,
    units: readonly string[],
    answers: Iterable<readonly [string, string]>,
  ): void {
    const owned = this.#of(owner)
    for (const u of units) owned.answered.add(u)
    for (const [key, text] of answers) owned.answers.set(key, text)
  }
}
