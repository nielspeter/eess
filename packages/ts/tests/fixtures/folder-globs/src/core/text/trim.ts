import { basename } from 'node:path'

export class Trim {}

export interface TrimOptions {
  name: string
}

export function useTrim(options: TrimOptions): string {
  return basename(options.name)
}
