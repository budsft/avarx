/** Error answers from the server, with their stable code. */
export class ApiError extends Error {
  constructor(
    message: string,
    readonly status: number,
    readonly code: string,
  ) {
    super(message)
    this.name = 'ApiError'
  }
}

let onSignedOut = () => {}

/** Called when the server no longer accepts the session. */
export function whenSignedOut(callback: () => void) {
  onSignedOut = callback
}

export async function request<T>(
  method: string,
  path: string,
  options: { body?: unknown; signal?: AbortSignal } = {},
): Promise<T> {
  let response: Response
  try {
    response = await fetch(`/api${path}`, {
      method,
      signal: options.signal,
      headers: options.body === undefined ? {} : { 'Content-Type': 'application/json' },
      body: options.body === undefined ? undefined : JSON.stringify(options.body),
    })
  } catch (error) {
    if (error instanceof DOMException && error.name === 'AbortError') throw error
    throw new ApiError('Avarx cannot be reached. Check that the server is running.', 0, 'offline')
  }
  if (response.status === 204) return undefined as T
  const body: unknown = await response.json().catch(() => null)
  if (response.ok) return body as T
  const error = (body as { error?: { code?: string; message?: string } } | null)?.error
  if (response.status === 401) onSignedOut()
  throw new ApiError(
    error?.message ? sentence(error.message) : `The server answered with status ${response.status}.`,
    response.status,
    error?.code ?? 'unknown',
  )
}

/** The server writes messages in lower case, so they can continue a line. */
function sentence(message: string) {
  const text = message.charAt(0).toUpperCase() + message.slice(1)
  return /[.!?]$/.test(text) ? text : `${text}.`
}

export const get = <T>(path: string, signal?: AbortSignal) => request<T>('GET', path, { signal })
export const post = <T = void>(path: string, body: unknown = {}) => request<T>('POST', path, { body })
export const put = <T = void>(path: string, body: unknown = {}) => request<T>('PUT', path, { body })
export const remove = (path: string) => request<void>('DELETE', path)

export const errorMessage = (error: unknown) =>
  error instanceof Error ? error.message : 'Something went wrong.'
