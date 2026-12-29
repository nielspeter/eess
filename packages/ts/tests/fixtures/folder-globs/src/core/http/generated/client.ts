import { basename } from 'node:path'

export class Client {}

export interface ClientOptions {
  name: string
}

export function useClient(options: ClientOptions): string {
  return basename(options.name)
}
