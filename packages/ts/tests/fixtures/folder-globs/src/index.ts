import { basename } from 'node:path'

export class Index {}

export interface IndexOptions {
  name: string
}

export function useIndex(options: IndexOptions): string {
  return basename(options.name)
}
