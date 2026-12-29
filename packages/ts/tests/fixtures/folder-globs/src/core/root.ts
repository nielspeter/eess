import { basename } from 'node:path'

export class Root {}

export interface RootOptions {
  name: string
}

export function useRoot(options: RootOptions): string {
  return basename(options.name)
}
