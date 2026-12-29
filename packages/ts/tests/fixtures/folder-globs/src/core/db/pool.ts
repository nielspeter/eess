import { basename } from 'node:path'

export class Pool {}

export interface PoolOptions {
  name: string
}

export function usePool(options: PoolOptions): string {
  return basename(options.name)
}
