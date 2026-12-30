/**
 * How many texts eess-md-native has parsed (ADR-025 clause 4), for the parse memo's counts.
 */
import { nativeBareAsk, nativeHandle } from '@nielspeter/eess/internal'
import { EESS_MD } from './native-asker.js'
import { member, NativeSeamError } from './native-read.js'

/**
 * How many document texts the engine has parsed in this process: what eess-md's parse memo counts
 * of its own parser, which the native build does not call (finding 4694). The count only grows;
 * `parseMemoStats` reports it from the memo's last reset.
 */
export function nativeParses(): number {
  const answer = nativeBareAsk(nativeHandle(), EESS_MD, { op: 'parses' })
  if (typeof answer['stdout'] !== 'string') {
    throw new NativeSeamError(
      `eess-native: parses not answered (${String(answer['declined'] ?? answer['fault'])}): ${String(answer['detail'])}`,
    )
  }
  const value = member(JSON.parse(answer['stdout']), 'value')
  if (typeof value !== 'number') throw new NativeSeamError('eess-md-native parses: no count')
  return value
}
