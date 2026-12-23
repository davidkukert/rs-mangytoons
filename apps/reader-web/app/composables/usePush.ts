import { DELIVERY_OPTIONS, REMOVE_PUSH_BROWSER, SAVE_PUSH_BROWSER } from '~/graphql/operations'
import type { DeliveryOptions } from '~/graphql/types'

/** Push was turned on in this browser: kept across sign-ins. */
const CHOSEN = 'mt.push'
const chosen = {
  get: () => {
    try {
      return localStorage.getItem(CHOSEN) === '1'
    }
    catch {
      return false
    }
  },
  set: (on: boolean) => {
    try {
      if (on) localStorage.setItem(CHOSEN, '1')
      else localStorage.removeItem(CHOSEN)
    }
    catch { /* storage blocked: asked again next time */ }
  },
}

// how many times it was turned off, to notice it while something is running
let turnedOff = 0

/** Push messages in this browser. The topics are account preferences. */
export function usePush() {
  const api = useApi()
  const supported = isApp() || ('serviceWorker' in navigator && 'PushManager' in window && 'Notification' in window)

  async function save(sub: PushSubscription) {
    const { endpoint, keys } = sub.toJSON()
    await api.request(SAVE_PUSH_BROWSER, { i: { endpoint, p256dh: keys?.p256dh, auth: keys?.auth } })
  }

  async function enableApp(key: string): Promise<string | null> {
    let i: Awaited<ReturnType<typeof native<'pushOn'>>>
    try {
      i = await native('pushOn', { key })
    }
    catch (e) {
      const reason = (e as Error).message
      return PUSH_HELP_APP[reason as keyof typeof PUSH_HELP_APP] ?? PUSH_HELP_APP.failed
    }
    await api.request(SAVE_PUSH_BROWSER, { i })
    chosen.set(true)
    return null
  }

  /** Asks the person, if needed. Returns what to tell them when it can't be. */
  async function enable(key: string): Promise<string | null> {
    if (!supported) return PUSH_HELP.unsupported
    if (isApp()) return enableApp(key)
    if (await Notification.requestPermission() !== 'granted') return PUSH_HELP.denied
    const worker = await navigator.serviceWorker.getRegistration()
    if (!worker) return PUSH_HELP.reload
    let sub = await worker.pushManager.getSubscription()
    // made for another key of the site
    if (sub && !sameKey(sub.options.applicationServerKey, key)) {
      await sub.unsubscribe()
      sub = null
    }
    try {
      sub ??= await worker.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: keyBytes(key) })
    }
    catch {
      return 'brave' in navigator ? PUSH_HELP.brave : PUSH_HELP.failed
    }
    await save(sub)
    chosen.set(true)
    return null
  }

  async function disable() {
    turnedOff++
    chosen.set(false)
    await api.request(REMOVE_PUSH_BROWSER)
    if (isApp()) return native('pushOff')
    const worker = supported ? await navigator.serviceWorker.getRegistration() : undefined
    await (await worker?.pushManager.getSubscription())?.unsubscribe()
  }

  /** After signing in again, this browser goes on getting messages. */
  async function resume() {
    if (!supported || !chosen.get()) return
    const before = turnedOff
    if (isApp() ? !(await native('pushAllowed')).allowed : Notification.permission !== 'granted') return
    const { deliveryOptions: o } = await api.request<{ deliveryOptions: DeliveryOptions }>(DELIVERY_OPTIONS)
    // the address of the app may have changed since the last time
    if (before !== turnedOff || !o.pushPublicKey || (!isApp() && o.pushHere)) return
    await enable(o.pushPublicKey)
    // turned off in the meantime: that is the last word
    if (before !== turnedOff) await disable()
  }

  return { supported, enable, disable, resume }
}
