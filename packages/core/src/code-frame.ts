import { called as nativeCalled, kernelText, passed as nativePassed } from './native-seam.js'
/**
 * Options for code frame generation.
 */
export interface CodeFrameOptions {
  /** Number of context lines before and after the target line. Default: 3 */
  contextLines?: number
}

/**
 * Generate a code frame showing source context around a target line.
 *
 * @param sourceText - Full source file text
 * @param targetLine - 1-based line number to highlight
 * @param options - Context line count
 * @returns Formatted code frame string, or empty string if targetLine is out of range
 */
export function generateCodeFrame(
  sourceText: string,
  targetLine: number,
  options?: CodeFrameOptions,
): string {
  return nativeCalled(
    'generateCodeFrame',
    '@nielspeter/eess',
    nativePassed([sourceText, targetLine, options]),
    () => {
      return kernelText('generateCodeFrame', [sourceText, targetLine, options ?? null])
    },
  )
}
