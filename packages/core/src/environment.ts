import type { OutputFormat } from './check-options.js'
import { called as nativeCalled, engineEnvironment, kernelCall } from './native-seam.js'

/**
 * Detect the current CI environment and return the appropriate output format: the kernel's reading
 * of the environment as it is now (finding 5956).
 *
 * - GitHub Actions: detected via GITHUB_ACTIONS env var
 * - Other CI: detected via CI env var (falls back to terminal)
 * - Local: terminal
 */
export function detectFormat(): OutputFormat {
  return nativeCalled('detectFormat', '@nielspeter/eess', [], () =>
    kernelCall('detectFormat', [engineEnvironment()]) === 'github' ? 'github' : 'terminal',
  )
}

/**
 * Check if running in any CI environment: the kernel's reading of the environment as it is now.
 */
export function isCI(): boolean {
  return nativeCalled(
    'isCI',
    '@nielspeter/eess',
    [],
    () => kernelCall('isCI', [engineEnvironment()]) === true,
  )
}

/**
 * One environment variable the native seam reads (`EESS_NATIVE_SURVEY`, `EESS_NATIVE_COUNTS`, `EESS_VIEW_CHECKER_LOG`),
 * read here, at the declared environment boundary (`eess/no-process-env`).
 */
export function environmentVariable(name: string): string | undefined {
  return process.env[name]
}

/** The whole environment, each variable that has a value: what a native engine's request carries. */
export function environmentVariables(): Record<string, string> {
  return Object.fromEntries(
    Object.entries(process.env).filter((e): e is [string, string] => typeof e[1] === 'string'),
  )
}
