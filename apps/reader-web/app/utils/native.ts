/**
 * The Android app (apps/reader-android) shows these same pages. Its bridge is
 * already in the window when they start; in a browser there is none.
 */
interface Bridge {
  isNativePlatform?: () => boolean
  nativePromise?: (plugin: string, method: string, options?: object) => Promise<unknown>
}
const bridge = () => import.meta.server ? undefined : (window as { Capacitor?: Bridge }).Capacitor

export const isApp = () => bridge()?.isNativePlatform?.() === true

/** What the app does and a page can't: MangytoonsPlugin.kt. */
interface Methods {
  pushAllowed: [undefined, { allowed: boolean }]
  pushOn: [{ key: string }, { endpoint: string, p256dh: string, auth: string }]
  pushOff: [undefined, undefined]
  clearNotices: [{ paths?: string[] }, undefined]
  openedAt: [undefined, { path?: string }]
  share: [{ title: string, url: string }, undefined]
  copy: [{ text: string }, undefined]
  saveFile: [{ name: string, type: string, text: string }, { saved: boolean }]
}
export function native<M extends keyof Methods>(method: M, options?: Methods[M][0]): Promise<Methods[M][1]> {
  return bridge()!.nativePromise!('Mangytoons', method, options ?? {}) as Promise<Methods[M][1]>
}

/** Status and navigation bars of the phone. */
export function systemBars(method: 'show' | 'hide' | 'setStyle', options: { style?: 'DARK' | 'LIGHT' } = {}) {
  void bridge()?.nativePromise?.('SystemBars', method, options).catch(() => undefined)
}

/** A page of the reader, from outside: never another site. */
export const isPagePath = (path: unknown): path is string => typeof path === 'string' && /^\/(?![/\\])/.test(path)

export async function copyText(text: string): Promise<void> {
  if (isApp()) await native('copy', { text })
  else await navigator.clipboard.writeText(text)
}

/** Gives the person a file. False: they gave up choosing where. */
export async function saveFile(name: string, type: string, text: string): Promise<boolean> {
  if (isApp()) return (await native('saveFile', { name, type, text })).saved
  const url = URL.createObjectURL(new Blob([text], { type }))
  Object.assign(document.createElement('a'), { href: url, download: name }).click()
  setTimeout(() => URL.revokeObjectURL(url), 10_000)
  return true
}
