import type { SourceFile } from 'ts-morph'
import { nativeCalled, nativePassed } from '@nielspeter/eess/internal'
import { nativeTsText } from '../native-call.js'
import { loadedTsconfigsOf } from './project.js'

/**
 * Project-relative paths and globs (plans 0067, 0148; bugs 0036, 0339, 0348): which globs read a
 * path from the project's root or the repository's, a file's project root, and whether a path glob
 * matches a file's path by any of its names from its roots. Each is the engine's reading
 * (`eess_ts_native::called`, finding 5209); the host says only which tsconfigs the caller's
 * project was loaded from.
 */

/** The folder of a tsconfig path, `/` for one at the top; `undefined` for an empty or bare name. */
export function rootFromTsConfigPath(tsConfigPath: string): string | undefined {
  return nativeCalled(
    'rootFromTsConfigPath',
    '@nielspeter/eess-ts',
    nativePassed([tsConfigPath]),
    () => {
      return nativeTsText('rootFromTsConfigPath', [tsConfigPath])
    },
  )
}

/** A source file as the engine reads its roots: its path, and the tsconfigs its project came from. */
export function fileArg(sourceFile: SourceFile): Record<string, unknown> {
  const project = sourceFile.getProject()
  const configFilePath: unknown = project.getCompilerOptions().configFilePath
  return {
    path: sourceFile.getFilePath(),
    roots: loadedTsconfigsOf(project) ?? null,
    configFilePath: typeof configFilePath === 'string' ? configFilePath : null,
  }
}

/** The project root a source file lies under. */
export function rootOf(sourceFile: SourceFile, fallbackTsConfigPath?: string): string | undefined {
  return nativeCalled(
    'rootOf',
    '@nielspeter/eess-ts',
    nativePassed([sourceFile, fallbackTsConfigPath]),
    () => {
      return nativeTsText('rootOf', [fileArg(sourceFile), fallbackTsConfigPath ?? null])
    },
  )
}

/** `absolutePath` named from the file's project root; `undefined` above the root or with none. */
export function relativeToRoot(
  sourceFile: SourceFile,
  absolutePath: string,
  fallbackTsConfigPath?: string,
): string | undefined {
  return nativeCalled(
    'relativeToRoot',
    '@nielspeter/eess-ts',
    nativePassed([sourceFile, absolutePath, fallbackTsConfigPath]),
    () => {
      return nativeTsText('relativeToRoot', [
        fileArg(sourceFile),
        absolutePath,
        fallbackTsConfigPath ?? null,
      ])
    },
  )
}
