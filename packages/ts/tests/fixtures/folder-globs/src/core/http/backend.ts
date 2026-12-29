import { basename } from 'node:path'

export class Backend {}

export interface BackendOptions {
  name: string
}

export function useBackend(options: BackendOptions): string {
  return basename(options.name)
}
