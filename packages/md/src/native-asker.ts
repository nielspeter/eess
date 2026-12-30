/**
 * How eess-md asks its native engine (ADR-025 clause 3): the form of its answers this package reads,
 * said once here and sent with every request (`answers` of `eess-plan/1`;
 * `native/conformance/SCHEMA.md`, "The form a host reads", says when the number is raised).
 */
import type { NativeAsker } from '@nielspeter/eess/internal'

export const EESS_MD: NativeAsker = { dialect: 'eess-md', answers: 1 }
