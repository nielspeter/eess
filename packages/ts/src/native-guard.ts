/**
 * The guard a view stands behind: what a name of ts-morph's object answers, and whose class the view is
 * an instance of.
 *
 * **The class (bug 0748).** A rule narrows with `node instanceof ClassDeclaration` or reads
 * `node.constructor`, and the class it holds is the one the ts-morph it imports exports. The view answers
 * with that ts-morph's own class, where this process has loaded it (`native-readers.ts`), and loads none.
 * Members are still the view's: only the question about the class is answered from ts-morph, so none of
 * its methods answers in the view's place.
 *
 * - **No ts-morph loaded:** no rule holds a class of one, so `instanceof` has nothing to be wrong about.
 *   `constructor` is the view's own class, which goes by ts-morph's name.
 * - **More than one** whose class the rule may hold: an object is an instance of one of them only, and
 *   `instanceof` does not say which class it asks about. The question is refused by name. A library that
 *   asks `v instanceof Map` asks the same question, and is refused with it.
 */
import { member } from './native-read.js'
import { classesLoaded, ruleFileNow } from './native-readers.js'
import { tsMorphNamed } from './native-numberings.js'
import { adopterTsMorphAt, type Refuse } from './native-typescript.js'

/**
 * What the object a view stands in for has by a name: a method, a property, or nothing. ts-morph's own
 * object is the one rule (bug 0743): what it has and the view lacks is refused, and what it has not is
 * `undefined` here too. Libraries ask any value for names no ts-morph object has, to learn what it is:
 * `then` (`await`), `toJSON`, `length` (lodash's, underscore's and Ramda's "is it a list?"), `message`,
 * `nodeType` (Vitest's and chai's printers). No list of them ends. The price is a member a later
 * ts-morph adds: `undefined` until the shape file has it, which `tests/core/view-members.test.ts` and
 * `tests/core/ts-morph-shape.test.ts` fail on.
 */
export type MemberIs = 'method' | 'property' | 'absent'

/** A member as a refusal names it: a method by its call. */
export const memberNamed = (name: string, is: MemberIs): string =>
  is === 'method' ? `${name}()` : name

/** What a question about a view's class is called where it is refused. */
export const CLASS_ASKED = 'the class (`instanceof`, `constructor`)'

/** The class `name` of the ts-morph the rule holds one of; `undefined` where none is loaded. */
function classHeld(name: string, refuse: Refuse): object | undefined {
  const { seen, unseen } = classesLoaded()
  const [only, another] = seen
  if (another !== undefined || unseen.length > 0) return refuse(whoseUnknown({ seen, unseen }))
  if (only === undefined) return undefined
  const found = member(only.exports, name)
  return typeof found === 'function'
    ? found
    : refuse(`${tsMorphNamed(only.morph)} exports no class ${name}.`)
}

/** Why a class cannot be told with these ts-morphs loaded, and what to do: as the numbers' refusal says it (`native-numberings.ts`), where the rule file is known and where not. */
function whoseUnknown({ seen, unseen }: ReturnType<typeof classesLoaded>): string {
  const file = ruleFileNow()
  const its = file === undefined ? undefined : adopterTsMorphAt(file)
  const loaded = [
    ...seen.map(
      ({ morph }) =>
        tsMorphNamed(morph) + (morph === its ? `, which ${String(file)} resolves,` : ''),
    ),
    ...unseen.map(
      (m) =>
        `${tsMorphNamed(m)} without the ts-morph that brought it (a bundler inlined it, it was taken out of \`require.cache\`, or \`@ts-morph/common\` was imported by itself)`,
    ),
  ]
  const [where, apart] =
    file === undefined
      ? ['process', 'run the rules of each ts-morph in a process of its own']
      : ['run', 'check these rules in a run that does not import the other']
  return (
    `this ${where} has loaded ${loaded.join(' and ')}, and eess-ts cannot see whose classes the rule compares with. A library that prints or compares the object asks for its class too. ` +
    "Fix: install one copy of ts-morph for both (`npm ls ts-morph` shows them), or ask a node with ts-morph's guards (`Node.isClassDeclaration(node)`) and a type or a symbol by its methods (`type.isUnion()`), which compare no class, " +
    `or ${apart}.`
  )
}

/** `found`'s prototype: where an `instanceof` walks on from. */
function prototypeOf(found: object): object | null {
  const p = member(found, 'prototype')
  return typeof p === 'object' ? p : null
}

/** A proxy's own member, read as the proxy's `get` reads it (`Reflect.get`). */
function own(target: object, key: PropertyKey, receiver: unknown): unknown {
  const v: unknown = Reflect.get(target, key, receiver)
  return v
}

/** What a guard is told of the objects it stands before. */
interface Guarded<T extends object> {
  /** The name of their class in ts-morph. */
  readonly className: string
  /** What ts-morph's object has by a name. */
  readonly is: (name: string) => MemberIs
  /** Refuse a member the view lacks. */
  readonly refuse: (name: string, is: MemberIs, t: T) => never
  /** Refuse the question about the class ({@link CLASS_ASKED}). */
  readonly refuseClass: (t: T, why: string) => never
}

/**
 * The guard of the views `of` describes (decisions 4340, 4344; bugs 0743, 0748), one for all of them: a
 * member a view has is its own; one it has not is what `is` says of the object it stands in for
 * ({@link MemberIs}). A method is refused where it is called, as ts-morph's own guards read one without
 * calling it (`Node.hasStructure()`); a property where it is read; and a name that object has not is
 * `undefined` (finding 5571). `in` answers as it would on that object, and so do `instanceof` and
 * `constructor`, with the class of the ts-morph the rule holds ({@link classHeld}).
 */
export function guard<T extends object>(of: Guarded<T>): ProxyHandler<T> {
  const { className, is, refuse, refuseClass } = of
  const held = (t: T): object | undefined => classHeld(className, (why) => refuseClass(t, why))
  return {
    get(t, k, receiver) {
      if (k === 'constructor') return held(t) ?? own(t, k, receiver)
      if (typeof k !== 'string' || k in t) return own(t, k, receiver)
      const asked = is(k)
      if (asked === 'absent') return undefined
      return asked === 'method' ? () => refuse(k, asked, t) : refuse(k, asked, t)
    },
    has(t, k) {
      if (typeof k !== 'string') return k in t
      return is(k) !== 'absent' || k in Object.prototype
    },
    getPrototypeOf(t) {
      const found = held(t)
      if (found === undefined) return Reflect.getPrototypeOf(t)
      // JavaScript lets a proxy answer no other prototype once the object it guards takes no new member.
      if (!Object.isExtensible(t))
        return refuseClass(
          t,
          'the view was frozen (`Object.freeze()`, `Object.seal()` or `Object.preventExtensions()`), and JavaScript then lets it name no class of ts-morph. Fix: do not freeze it, or ask before.',
        )
      return prototypeOf(found)
    },
  }
}

/**
 * Put ts-morph's class `className` behind `view`, the prototype of a class whose objects stand behind no
 * guard (a comment range, which can be cloned so): `instanceof` walks from it to the class the rule
 * holds, and `constructor` is that class. `named` is the class below `view` that goes by ts-morph's name,
 * which is what a printer finds. Every other name read past `named` is `undefined`, never ts-morph's.
 */
export function linkTo(
  className: string,
  view: object,
  named: { prototype: object },
  refuse: Refuse,
): void {
  Object.defineProperty(view, 'constructor', {
    configurable: true,
    get: () => classHeld(className, refuse) ?? named,
  })
  const link = new Proxy(
    {},
    {
      getPrototypeOf(t) {
        const found = classHeld(className, refuse)
        return found === undefined ? Reflect.getPrototypeOf(t) : prototypeOf(found)
      },
    },
  )
  Object.setPrototypeOf(named.prototype, link)
}

/**
 * ts-morph's own `InvalidOperationError` (`@ts-morph/common`), which its `…OrThrow` methods throw:
 * the native view throws it where ts-morph would, with ts-morph's message. Like ts-morph's, its name
 * stays `Error`, so a stack names it as ts-morph's does.
 */
class InvalidOperationError extends Error {}

/**
 * ts-morph's own `ArgumentOutOfRangeError` (`@ts-morph/common`), which a position outside a file's
 * text throws: the native view throws it where ts-morph would, with ts-morph's message; its name
 * stays `Error`, as ts-morph's does.
 */
class ArgumentOutOfRangeError extends Error {}

/**
 * `own`, or the error of the ts-morph the rule holds that `args` make of its class `name`, so a rule that
 * catches it knows it by `instanceof`. Where more than one is loaded it is `own`: to refuse in place of an
 * error would fail a rule that only catches it.
 */
function errorHeld(own: Error, name: string, args: unknown[]): Error {
  const { seen } = classesLoaded()
  const found = seen.length === 1 ? member(seen[0]?.exports, name) : undefined
  const made: unknown = typeof found === 'function' ? Reflect.construct(found, args) : own
  return made instanceof Error ? made : own
}
/** What ts-morph's `…OrThrow` methods throw, with its message. */
export const invalidOperation = (message: string): Error =>
  errorHeld(new InvalidOperationError(message), 'InvalidOperationError', [message])
/** What ts-morph throws of an argument `name` whose `value` lies outside `range`, with its message. */
export function argumentOutOfRange(
  name: string,
  value: number,
  range: readonly [number, number],
): Error {
  const message = `Argument Error (${name}): Range is ${String(range[0])} to ${String(range[1])}, but ${String(value)} was provided.`
  return errorHeld(new ArgumentOutOfRangeError(message), 'ArgumentOutOfRangeError', [
    name,
    value,
    range,
  ])
}
