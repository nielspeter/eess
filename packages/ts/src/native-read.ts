/**
 * Reading what the native engine answers and what a caller's object holds, without a cast (ADR-005):
 * each reader checks the value it is given and answers a typed value, or the empty one where the
 * value is not of that shape. The engine's answers follow `eess-plan-1.schema.json`, so an empty
 * answer is one the schema does not allow, which the host reads as not judged.
 */
import {
  isRecord,
  nativeMember,
  nativeCallMethod,
  nativeRec,
  nativeList,
  nativeNums,
  nativeStrs,
  nativeMessageOf,
} from '@nielspeter/eess/internal'

// The kernel's readers (finding 5956 step 11b), under eess-ts's names.

/** `v` as an object of named values, or `{}`. */
export const rec = nativeRec

/** `v` as a list, or `[]`. */
export const list = nativeList

/** The numbers of the list `v`. */
export const nums = nativeNums

/** The strings of the list `v`. */
export const strs = nativeStrs

/** The message of a thrown value: `error.message`, else the value itself. */
export const messageOf = nativeMessageOf

/** The objects of the list `v`. */
export function recs(v: unknown): Record<string, unknown>[] {
  return list(v).filter(isRecord)
}

/** `v` if it is a string, else `undefined`. */
export function str(v: unknown): string | undefined {
  return typeof v === 'string' ? v : undefined
}

/** `v` if it is a number, else `undefined`. */
export function num(v: unknown): number | undefined {
  return typeof v === 'number' ? v : undefined
}

/** A member of `o` by name: what a property access reads, for an object of any class (the kernel's). */
export const member = nativeMember

/** A method of `o` called on `o`, if `o` has one by that name; `undefined` otherwise (the kernel's). */
export const callMethod = nativeCallMethod

/** `f` called with `args` (a function the caller wrote, run as the caller wrote it). */
export function callFn(f: unknown, ...args: unknown[]): unknown {
  if (typeof f !== 'function') return undefined
  const out: unknown = Reflect.apply(f, undefined, args)
  return out
}

/** The name of `o`'s class (`o.constructor.name`), or `fallback`. */
export function classNameOf(o: unknown, fallback: string): string {
  return str(member(member(o, 'constructor'), 'name')) ?? fallback
}

/** `o`'s prototype, if it has one that is an object. */
export function protoOf(o: object): object | null {
  const p: unknown = Object.getPrototypeOf(o)
  return typeof p === 'object' ? p : null
}

/** A proxy's own member, read as the proxy's `get` reads it (`Reflect.get`). */
function own(target: object, key: PropertyKey, receiver: unknown): unknown {
  const v: unknown = Reflect.get(target, key, receiver)
  return v
}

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

/**
 * `target` behind a guard (decisions 4340, 4344; bug 0743): a member it has is its own; one it has not
 * is what `is` says of the object it stands in for ({@link MemberIs}). A method is refused by `refuse`
 * where it is called, as ts-morph's own guards read one without calling it (`Node.hasStructure()`); a
 * property where it is read; and a name that object has not is `undefined` (finding 5571). `in` answers
 * as it would on that object.
 */
export function refusing<T extends object>(
  target: T,
  is: (name: string) => MemberIs,
  refuse: (name: string, is: MemberIs, t: T) => never,
): T {
  return new Proxy(target, {
    get(t, k, receiver) {
      if (typeof k !== 'string' || k in t) return own(t, k, receiver)
      const member = is(k)
      if (member === 'absent') return undefined
      return member === 'method' ? () => refuse(k, member, t) : refuse(k, member, t)
    },
    has(t, k) {
      if (typeof k !== 'string') return k in t
      return is(k) !== 'absent' || k in Object.prototype
    },
  })
}

/**
 * The engine's elements as the element type `T` a builder's `select()` hands back. They are views
 * that stand in for ts-morph's nodes and answer what eess-ts's elements read (decision 4340), which
 * no type can say: this is the one place the host says it without a check, written as an overload
 * rather than an `as` (ADR-005), and the view's refusals (`EessViewError`) are what keep it honest.
 */
export function standIns<T>(elements: readonly unknown[]): T[]
export function standIns(elements: readonly unknown[]): unknown[] {
  return [...elements]
}

/**
 * ts-morph's own `InvalidOperationError` (`@ts-morph/common`), which its `…OrThrow` methods throw:
 * the native view throws it where ts-morph would, with ts-morph's message. Like ts-morph's, its name
 * stays `Error`, so a stack names it as ts-morph's does.
 */
export class InvalidOperationError extends Error {}

/**
 * ts-morph's own `ArgumentOutOfRangeError` (`@ts-morph/common`), which a position outside a file's
 * text throws: the native view throws it where ts-morph would, with ts-morph's message; its name
 * stays `Error`, as ts-morph's does.
 */
export class ArgumentOutOfRangeError extends Error {}
