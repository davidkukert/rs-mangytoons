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

/** Push messages in this browser. The topics are account preferences. */
export function usePush() {
  const api = useApi()
  const supported = 'serviceWorker' in navigator && 'PushManager' in window && 'Notification' in window

  async function save(sub: PushSubscription) {
    const { endpoint, keys } = sub.toJSON()
    await api.request(SAVE_PUSH_BROWSER, { i: { endpoint, p256dh: keys?.p256dh, auth: keys?.auth } })
  }

  /** Asks the person, if needed. Returns what to tell them when it can't be. */
  async function enable(key: string): Promise<string | null> {
    if (!supported) return PUSH_HELP.unsupported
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
    chosen.set(false)
    await api.request(REMOVE_PUSH_BROWSER)
    const worker = supported ? await navigator.serviceWorker.getRegistration() : undefined
    await (await worker?.pushManager.getSubscription())?.unsubscribe()
  }

  /** After signing in again, this browser goes on getting messages. */
  async function resume() {
    if (!supported || !chosen.get() || Notification.permission !== 'granted') return
    const { deliveryOptions: o } = await api.request<{ deliveryOptions: DeliveryOptions }>(DELIVERY_OPTIONS)
    if (o.pushPublicKey && !o.pushHere) await enable(o.pushPublicKey)
  }

  return { supported, enable, disable, resume }
}
