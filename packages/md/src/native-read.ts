/**
 * Reading what eess-md-native answers and what a caller's object holds, without a cast (ADR-005), as
 * eess-ts's `native-read.ts` does: each reader checks the value it is given and answers a typed
 * value, or the empty one where the value is not of that shape. The few places where the engine's
 * data stands in for one of eess-md's own types are named functions written as overloads (below),
 * each saying why, as eess-ts's `standIns` (finding 4740).
 */
import type { Root } from 'mdast'
import {
  nativeMember,
  nativeCallMethod,
  nativeRec,
  nativeList,
  nativeNums,
  nativeStrs,
} from '@nielspeter/eess/internal'
import type { MdDocument } from './model/document.js'

/** A member of `o` by name: what a property access reads, for an object of any class (the kernel's). */
export const member = nativeMember

/** A method of `o` called on `o`, if `o` has one by that name; `undefined` otherwise (the kernel's). */
export const callMethod = nativeCallMethod

/**
 * What eess-md's host throws where the engine did not answer a request, or answered what the host
 * cannot read: a fault of the engine or its library, never a finding. Its name stays `Error`.
 */
export class NativeSeamError extends Error {}

/** `v` as an object of named values, or `{}` (the kernel's). */
export const rec = nativeRec

/** `v` as a list, or `[]` (the kernel's). */
export const list = nativeList

/** The numbers of the list `v` (the kernel's). */
export const nums = nativeNums

/** `v` if it is a number, else `undefined`. */
export function num(v: unknown): number | undefined {
  return typeof v === 'number' ? v : undefined
}

/** The strings of the list `v` (the kernel's). */
export const strs = nativeStrs

/**
 * A tree the engine read (`read`'s `fm` and `plain` readings): mdast's `Root` as data, the same
 * tree `fromMarkdown` makes, which no type can check. The engine's trees are proven against
 * eess-md's own by the recorded cases and the package's suite.
 */
export function engineTree(v: object): Root
export function engineTree(v: object): unknown {
  return v
}

/**
 * A document's model parts the engine read (`read`'s `model`): its sections, tables and code
 * blocks as `buildDocument` makes them, data no type can check, proven as `engineTree`'s trees.
 */
export function engineModel(v: object): Pick<MdDocument, 'sections' | 'tables' | 'codeBlocks'>
export function engineModel(v: object): unknown {
  return v
}

/**
 * A document of a corpus the engine holds: `buildDocument`'s members, each read from the engine
 * when code asks (`native-documents.ts`), on an object no type can say holds them until they are read.
 */
export function engineDocument(v: object): MdDocument
export function engineDocument(v: object): unknown {
  return v
}

/**
 * The elements a builder's `select()` hands back, each made from the engine's view of it as the
 * builder makes it (`elementOf` in `native-collect.ts`): the builder's element type `T`, which no
 * type can say of a view; the views are proven field for field by eess's recorded cases.
 */
export function engineElements<T>(elements: readonly unknown[]): T[]
export function engineElements(elements: readonly unknown[]): unknown[] {
  return [...elements]
}
