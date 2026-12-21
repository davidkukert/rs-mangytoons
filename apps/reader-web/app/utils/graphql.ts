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
    return ['NETWORK_ERROR', 'SERVICE_UNAVAILABLE', 'RATE_LIMITED', 'INTERNAL_SERVER_ERROR'].includes(this.code)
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
}

export async function executeGraphQL<T>(opts: ExecuteOptions): Promise<T> {
  const doFetch = opts.fetchImpl ?? fetch
  const headers: Record<string, string> = { 'content-type': 'application/json' }
  if (opts.token) headers.authorization = `Bearer ${opts.token}`
  let res: Response
  try {
    res = await doFetch(opts.url, {
      method: 'POST',
      headers,
      body: JSON.stringify({ query: opts.query, variables: opts.variables ?? {} }),
      keepalive: opts.keepalive,
      signal: opts.signal,
    })
  }
  catch {
    throw new ApiError('Não foi possível conectar ao servidor.', { code: 'NETWORK_ERROR' })
  }
  let body: GraphQLResponse<T> | undefined
  try {
    body = await res.json() as GraphQLResponse<T>
  }
  catch {
    body = undefined
  }
  const first = body?.errors?.[0]
  if (first) throw new ApiError(first.message, first.extensions)
  if (!res.ok || !body || body.data == null) {
    const code = res.status >= 500 || res.status === 0 ? 'SERVICE_UNAVAILABLE' : 'INTERNAL_SERVER_ERROR'
    throw new ApiError('O serviço está indisponível no momento.', { code })
  }
  return body.data
}
