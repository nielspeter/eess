const send = async (method: string, path: string, body?: unknown): Promise<unknown> =>
  (await fetch(`/backend${path}`, { method, body: JSON.stringify(body) })).json()

/** Every call to the shop's service goes through this object. */
export const api = {
  get: (path: string) => send('GET', path),
  post: (path: string, body: unknown) => send('POST', path, body),
  delete: (path: string) => send('DELETE', path),
}
