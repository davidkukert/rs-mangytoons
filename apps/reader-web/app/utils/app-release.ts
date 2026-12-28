/** The Android app offered in the site (`/app/release.json`, written by scripts/android.sh). */
export interface AppRelease { version: string, file: string, size: number, sha256: string }

export function parseRelease(raw: unknown): AppRelease | null {
  const r = raw as Partial<AppRelease> | null
  const ok = !!r && /^\d+\.\d+\.\d+(-rc\.\d+)?$/.test(String(r.version)) && /^[\w.-]+\.apk$/.test(String(r.file))
    && Number.isInteger(r.size) && r.size! > 0 && /^[0-9a-f]{64}$/.test(String(r.sha256))
  return ok ? { version: r!.version!, file: r!.file!, size: r!.size!, sha256: r!.sha256! } : null
}

/** Whether version `a` comes before `b`; a candidate (`-rc.1`) comes before its release. */
export function isOlder(a: string, b: string): boolean {
  const parts = (v: string) => {
    const [core = '', rc] = v.split('-rc.')
    return [...core.split('.').map(Number), rc === undefined ? Infinity : Number(rc)]
  }
  const [x, y] = [parts(a), parts(b)]
  const i = x.findIndex((n, k) => n !== y[k])
  return i !== -1 && x[i]! < y[i]!
}

/** Version offered by this site, told in the page itself; empty when there is none. */
export function offeredApp(): string {
  if (import.meta.server) return ''
  const v = document.querySelector<HTMLMetaElement>('meta[name="mt-app"]')?.content ?? ''
  return /^\d/.test(v) ? v : ''
}
