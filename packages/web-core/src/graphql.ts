/** Minimal GraphQL-over-HTTP client (no external dependencies). */

export interface FieldError {
  field: string
  message: string
}

interface ErrorExtensions {
  code?: string
  reason?: string
  fields?: FieldError[]
  retryAfter?: number
  requestId?: string
}

interface GraphQLResponse<T> {
  data?: T | null
  errors?: { message: string, extensions?: ErrorExtensions }[]
}

/** Error raised for failed operations; `code` mirrors `extensions.code`. */
export class ApiError extends Error {
  readonly code: string
  readonly reason?: string
  readonly fields: FieldError[]
  readonly retryAfter?: number
  readonly requestId?: string

  constructor(message: string, ext: ErrorExtensions = {}) {
    super(message)
    this.name = 'ApiError'
    this.code = ext.code ?? 'INTERNAL_SERVER_ERROR'
    this.reason = ext.reason
    this.fields = ext.fields ?? []
    this.retryAfter = ext.retryAfter
    this.requestId = ext.requestId
  }

  /** Network failures and server outages: worth retrying later. */
  get isTransient(): boolean {
    return ['NETWORK_ERROR', 'TIMEOUT', 'SERVICE_UNAVAILABLE', 'RATE_LIMITED', 'INTERNAL_SERVER_ERROR'].includes(this.code)
  }

  fieldError(field: string): string | undefined {
    return this.fields.find(f => f.field === field)?.message
  }
}

export interface ExecuteOptions {
  url: string
  query: string
  variables?: Record<string, unknown>
  token?: string | null
  fetchImpl?: typeof fetch
  /** Lets the request outlive the page (used when flushing on unload). */
  keepalive?: boolean
  signal?: AbortSignal
  /** Gives up after this long without the whole answer. */
  timeoutMs?: number
}

/** A connection can hang without failing: nothing waits longer than this for an answer. */
export const REQUEST_TIMEOUT_MS = 20_000

export async function executeGraphQL<T>(opts: ExecuteOptions): Promise<T> {
  const doFetch = opts.fetchImpl ?? fetch
  const headers: Record<string, string> = { 'content-type': 'application/json' }
  if (opts.token) headers.authorization = `Bearer ${opts.token}`
  // AbortSignal.any() is too new for some phones
  const giveUp = new AbortController()
  let timedOut = false
  const timer = setTimeout(() => {
    timedOut = true
    giveUp.abort()
  }, opts.timeoutMs ?? REQUEST_TIMEOUT_MS)
  const cancel = () => giveUp.abort()
  if (opts.signal?.aborted) cancel()
  opts.signal?.addEventListener('abort', cancel)
  let res: Response
  let body: GraphQLResponse<T> | undefined
  try {
    res = await doFetch(opts.url, {
      method: 'POST',
      headers,
      body: JSON.stringify({ query: opts.query, variables: opts.variables ?? {} }),
      keepalive: opts.keepalive,
      signal: giveUp.signal,
    })
    try {
      body = await res.json() as GraphQLResponse<T>
    }
    catch (e) {
      // cut in the middle, or not JSON
      if (giveUp.signal.aborted) throw e
    }
  }
  catch {
    // a change may have been made all the same: only the answer didn't come
    if (timedOut) throw new ApiError(opts.query.trimStart().startsWith('mutation') ? 'A resposta demorou demais. Veja se a mudança foi feita antes de repetir.' : 'A resposta demorou demais. Confira sua conexão e tente novamente.', { code: 'TIMEOUT' })
    throw new ApiError('Não foi possível conectar ao servidor.', { code: 'NETWORK_ERROR' })
  }
  finally {
    clearTimeout(timer)
    opts.signal?.removeEventListener('abort', cancel)
  }
  const first = body?.errors?.[0]
  if (first) throw new ApiError(first.message, first.extensions)
  if (!res.ok || !body || body.data == null) {
    const code = res.status >= 500 || res.status === 0 ? 'SERVICE_UNAVAILABLE' : 'INTERNAL_SERVER_ERROR'
    throw new ApiError('O serviço está indisponível no momento.', { code })
  }
  return body.data
}
