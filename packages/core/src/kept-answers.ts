import { registerCacheReset } from './cache-registry.js'

/** One answer the engine gave for a unit's questions: its key, and its text where it vouched for it. */
export interface KeptRow {
  readonly unit: string
  readonly key: readonly (string | boolean)[]
  /** The answer as the engine wrote it; absent where the engine did not vouch for it. */
  readonly text?: string
}

/** A question asked of a unit (a document) of the owner (a held corpus), by its key. */
export interface KeptQuestion {
  readonly unit: string
  readonly key: readonly (string | boolean)[]
}

/** What is kept for one owner. */
interface Owned {
  /** Answers by key, as the engine's text. */
  readonly answers: Map<string, string>
  /** Units whose answers were asked. */
  readonly answered: Set<string>
  /** Of those, units the engine gave at least one answer for. */
  readonly holding: Set<string>
  /** Units of the owner a question was asked of. */
  readonly asked: Set<string>
}

/**
 * Answers the engine computed, kept with the object they are about (a held corpus) so a question
 * asked again asks the engine nothing (spike 0702's review, item 2; bug 0698). The one mechanism a
 * dialect keeps such answers with:
 *
 * - each answer is kept as the engine's text, by its question's key written as data (the question's
 *   own inputs), and handed out as a fresh parse, so no two callers share an object;
 * - only an answer the engine vouches it read from the held data alone is kept;
 * - answers are asked in batches of the owner's units, the asked unit first, each batch at most
 *   twice the units asked of, counted in units as sparse as those answered so far (units answered per
 *   unit that held an answer), less the units answered: a pass over every unit in order asks O(log n)
 *   times however few units hold answers, and questions scattered over many units ask for about twice
 *   as many units as they asked of;
 * - they go with their owner, and every kept answer at `clearRegisteredCaches()`.
 */
export class KeptAnswers {
  #byOwner = new WeakMap<object, Owned>()

  constructor() {
    registerCacheReset(() => {
      this.#byOwner = new WeakMap()
    })
  }

  /**
   * The answer to `question`: kept, a fresh copy; else asked with a batch of the owner's `units`
   * (`ask(batch)`: every answer the engine gave for those units), kept and handed out; `undefined`
   * where none is kept for it (a unit the owner does not hold, a question the engine gave no answer
   * for, an answer it did not vouch for), for the caller to ask singly.
   */
  answer(
    owner: object,
    question: KeptQuestion,
    units: () => readonly string[],
    ask: (batch: readonly string[]) => Iterable<KeptRow>,
  ): unknown {
    const owned = this.#of(owner)
    const key = JSON.stringify(question.key)
    const kept = owned.answers.get(key)
    if (kept !== undefined) {
      owned.asked.add(question.unit)
      return fresh(kept)
    }
    if (owned.answered.has(question.unit)) return undefined
    const all = units()
    const at = all.indexOf(question.unit)
    if (at < 0) return undefined
    owned.asked.add(question.unit)
    const batch = KeptAnswers.#batch(owned, all, at)
    for (const row of ask(batch)) {
      owned.holding.add(row.unit)
      if (row.text !== undefined) owned.answers.set(JSON.stringify(row.key), row.text)
    }
    for (const u of batch) owned.answered.add(u)
    const answered = owned.answers.get(key)
    return answered === undefined ? undefined : fresh(answered)
  }

  /**
   * The units to ask with the one at `at` of `all`: those not answered, from it on and then from the
   * start, at most twice the units asked of, counted in units as sparse as those answered so far
   * (units answered per unit that held an answer), less the units answered.
   */
  static #batch(owned: Owned, all: readonly string[], at: number): string[] {
    const sparse = owned.holding.size > 0 ? owned.answered.size / owned.holding.size : 1
    const size = Math.max(1, Math.ceil(2 * owned.asked.size * sparse - owned.answered.size))
    return [...all.slice(at), ...all.slice(0, at)]
      .filter((u) => !owned.answered.has(u))
      .slice(0, size)
  }

  /** What is kept for `owner`, made empty the first time it is asked of. */
  #of(owner: object): Owned {
    let owned = this.#byOwner.get(owner)
    if (owned === undefined) {
      owned = { answers: new Map(), answered: new Set(), holding: new Set(), asked: new Set() }
      this.#byOwner.set(owner, owned)
    }
    return owned
  }
}

/** A kept answer's text, parsed: a copy of its own. */
function fresh(text: string): unknown {
  const copy: unknown = JSON.parse(text)
  return copy
}
