/**
 * Uploads via the GraphQL multipart request spec, with progress reporting,
 * client-side checks and batching.
 */
import { ApiError } from '#web-core/graphql'

/** What the API takes, by extension: it converts everything to WebP. */
export const TYPE_BY_EXTENSION: Record<string, string> = {
  jpg: 'image/jpeg', jpeg: 'image/jpeg', png: 'image/png', webp: 'image/webp', gif: 'image/gif',
  avif: 'image/avif', tif: 'image/tiff', tiff: 'image/tiff', bmp: 'image/bmp',
}
export const ACCEPTED_TYPES = [...new Set(Object.values(TYPE_BY_EXTENSION))]
export const ACCEPTED_NAMES = 'JPEG, PNG, WebP, GIF, AVIF, TIFF ou BMP'
// some systems don't know the type of the less common ones
export const ACCEPT_ATTR = [...ACCEPTED_TYPES, ...Object.keys(TYPE_BY_EXTENSION).map(e => `.${e}`)].join(',')
export const extension = (path: string) => /\.([^./]+)$/.exec(path)?.[1]?.toLowerCase() ?? ''
export const MAX_FILE_BYTES = 20 * 1024 * 1024

export interface UploadItem {
  /** Variable path, e.g. `variables.files.0`. */
  path: string
  file: Blob
  name: string
}

/** `operations` and `map` fields of the multipart spec. */
export function buildMultipartFields(query: string, variables: Record<string, unknown>, items: UploadItem[]) {
  const map: Record<string, string[]> = {}
  items.forEach((it, i) => {
    map[String(i)] = [it.path]
  })
  return { operations: JSON.stringify({ query, variables }), map: JSON.stringify(map) }
}

/** No browser but Safari shows a TIFF; the site gets it converted. */
export const canPreview = (f: { name: string }) => TYPE_BY_EXTENSION[extension(f.name)] !== 'image/tiff'

/** Orders names like a person would: 2.png before 10.png. */
export function naturalCompare(a: string, b: string): number {
  return a.localeCompare(b, undefined, { numeric: true, sensitivity: 'base' })
}

export interface FileProblem {
  name: string
  reason: string
}

/** Quick checks before sending (the server re-validates the real content). */
export function checkFiles(files: { name: string, size: number, type: string }[], maxBytes = MAX_FILE_BYTES): FileProblem[] {
  const problems: FileProblem[] = []
  for (const f of files) {
    if (!ACCEPTED_TYPES.includes(f.type || TYPE_BY_EXTENSION[extension(f.name)] || '')) problems.push({ name: f.name, reason: `formato não suportado (use ${ACCEPTED_NAMES})` })
    else if (f.size > maxBytes) problems.push({ name: f.name, reason: `maior que ${Math.round(maxBytes / 1024 / 1024)} MB` })
    else if (f.size === 0) problems.push({ name: f.name, reason: 'arquivo vazio' })
  }
  return problems
}

/** Images sent at once. Less, until the page is closed, when the API needs too long for them. */
export class Pace {
  constructor(public files = 10) {}

  /** After the API refused `sent` images: false if there is nothing left to split. */
  slowDown(sent: number): boolean {
    if (sent <= 1) return false
    this.files = Math.min(this.files, Math.floor(sent / 2))
    return true
  }
}
export const pace = new Pace()

/** The API kept nothing: the images would take too long to convert together. */
export const isTooSlow = (e: unknown) => e instanceof ApiError && e.code === 'UPLOAD_TOO_SLOW'

/**
 * Splits files into ordered batches limited by count and total size. Small
 * ones: the API converts each image before answering, and the proxy waits 100 s.
 */
export function batchFiles<T extends { size: number }>(files: T[], maxCount = pace.files, maxBytes = 30 * 1024 * 1024): T[][] {
  const batches: T[][] = []
  let current: T[] = []
  let bytes = 0
  for (const f of files) {
    if (current.length && (current.length >= maxCount || bytes + f.size > maxBytes)) {
      batches.push(current)
      current = []
      bytes = 0
    }
    current.push(f)
    bytes += f.size
  }
  if (current.length) batches.push(current)
  return batches
}

export interface MultipartOptions {
  url: string
  token: string | null
  query: string
  variables: Record<string, unknown>
  items: UploadItem[]
  onProgress?: (loaded: number, total: number) => void
}

const STALLED_MS = 60_000
const PROCESSING_MS = 5 * 60_000

/** Sends a multipart GraphQL request with XHR (fetch has no upload progress). */
export function sendMultipart<T>(o: MultipartOptions): Promise<T> {
  const { operations, map } = buildMultipartFields(o.query, o.variables, o.items)
  const form = new FormData()
  form.append('operations', operations)
  form.append('map', map)
  o.items.forEach((it, i) => form.append(String(i), it.file, it.name))
  return new Promise<T>((resolve, reject) => {
    const xhr = new XMLHttpRequest()
    xhr.open('POST', o.url)
    if (o.token) xhr.setRequestHeader('authorization', `Bearer ${o.token}`)
    // given up when nothing moves, never for being big
    let timer: ReturnType<typeof setTimeout> | undefined
    const patience = (ms: number) => {
      clearTimeout(timer)
      timer = setTimeout(() => {
        reject(new ApiError('O envio parou no meio. Confira sua conexão e tente de novo.', { code: 'TIMEOUT' }))
        xhr.abort()
      }, ms)
    }
    patience(STALLED_MS)
    // everything is there: the API still checks and keeps each image
    xhr.upload.onload = () => patience(PROCESSING_MS)
    xhr.onloadend = () => clearTimeout(timer)
    xhr.upload.onprogress = (e) => {
      patience(STALLED_MS)
      if (e.lengthComputable) o.onProgress?.(e.loaded, e.total)
    }
    xhr.onerror = () => reject(new ApiError('Falha de conexão durante o envio.', { code: 'NETWORK_ERROR' }))
    xhr.onload = () => {
      let body: { data?: T, errors?: { message: string, extensions?: Record<string, unknown> }[] } | null
      try {
        body = JSON.parse(xhr.responseText)
      }
      catch {
        body = null
      }
      const err = body?.errors?.[0]
      if (err) return reject(new ApiError(err.message, err.extensions as never))
      if (xhr.status >= 400 || !body?.data) {
        const code = xhr.status === 413 ? 'PAYLOAD_TOO_LARGE' : xhr.status >= 500 ? 'SERVICE_UNAVAILABLE' : 'INTERNAL_SERVER_ERROR'
        return reject(new ApiError(xhr.status === 413 ? 'Arquivos grandes demais para um único envio.' : 'O envio falhou.', { code }))
      }
      resolve(body.data)
    }
    xhr.send(form)
  })
}

/**
 * Bytes sent of each file of a batch, from the bytes sent of the whole request
 * (files go in order; the small multipart overhead is ignored).
 */
export function perFileProgress(sizes: readonly number[], loaded: number): number[] {
  let left = Math.max(0, loaded)
  return sizes.map((size) => {
    const done = Math.min(size, left)
    left -= done
    return done
  })
}
