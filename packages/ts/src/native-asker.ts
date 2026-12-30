/**
 * How eess-ts asks the native engines (ADR-025 clause 3): whose engine, and the form of its answers
 * this package reads, said once here and sent with every request (`answers` of `eess-plan/1`;
 * `native/conformance/SCHEMA.md`, "The form a host reads", says when a number is raised).
 */
import type { NativeAsker } from '@nielspeter/eess/internal'

/** eess-ts's own engine. */
export const EESS_TS: NativeAsker = { dialect: 'eess-ts', answers: 1 }

/** The kernel's, whose answer to `derived` is read here and not by the kernel (`native-disk-read.ts`). */
export const EESS: NativeAsker = { dialect: 'eess', answers: 1 }
