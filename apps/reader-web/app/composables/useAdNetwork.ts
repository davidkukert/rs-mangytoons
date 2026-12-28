/** Each network is asked about on its own. */
export type Network = 'google' | 'aads'
const KEYS: Record<Network, string> = { google: 'mt.anuncios', aads: 'mt.anuncios.aads' }
type Choice = 'yes' | 'no'
type Queue = unknown[] & { requestNonPersonalizedAds?: number }

let script: Promise<boolean> | undefined

/** What the person said about ads of a network, kept in this browser. */
function read(n: Network): Choice | null {
  if (import.meta.server) return null
  try {
    const v = localStorage.getItem(KEYS[n])
    return v === 'yes' || v === 'no' ? v : null
  }
  catch {
    return null
  }
}

/** The server only lets the network in when set to, and on some pages: there, the
    scripts have a nonce; elsewhere, an empty one. Without this server, none. */
function pageAllows(): boolean {
  const s = document.querySelector<HTMLScriptElement>('script[nonce]')
  return !s || !!s.nonce
}

/** Nothing of a network loads before the person accepts. The code of Google runs in
    the page; the one of A-ADS, only in a frame (AdBanner). */
export function useAdNetwork() {
  const choices = useState<Record<Network, Choice | null>>('ad-choices', () => ({ google: read('google'), aads: read('aads') }))
  /** a page had room for this network: worth asking */
  const offered = useState<Network | null>('ad-offered', () => null)
  /** the one to talk about */
  const network = computed<Network | null>(() => offered.value ?? (choices.value.aads ? 'aads' : choices.value.google ? 'google' : null))
  const choice = computed(() => (network.value ? choices.value[network.value] : null))
  /** asked again, from the footer or the profile */
  const asking = useState('ad-asking', () => false)
  const possible = () => import.meta.client && !isApp() && pageAllows()

  function choose(c: Choice) {
    const n = network.value
    if (!n) return
    choices.value = { ...choices.value, [n]: c }
    asking.value = false
    try {
      localStorage.setItem(KEYS[n], c)
    }
    catch { /* storage blocked: asked again next time */ }
    if (c === 'yes' || n !== 'google') return
    // the cookies it left on this site
    for (const name of ['__gads', '__gpi', '__eoi']) {
      for (const domain of ['', `; domain=.${location.hostname}`]) document.cookie = `${name}=; path=/; max-age=0${domain}`
    }
    // its code only leaves with the page
    if (script) location.reload()
  }

  /** False when it doesn't come: blocked, or without internet. */
  function load(client: string): Promise<boolean> {
    script ??= new Promise((resolve) => {
      const queue = ((window as unknown as { adsbygoogle?: Queue }).adsbygoogle ??= [])
      // for everyone: minors use the site too
      queue.requestNonPersonalizedAds = 1
      const s = document.createElement('script')
      s.async = true
      s.crossOrigin = 'anonymous'
      s.dataset.privacyTreatments = 'disablePersonalization'
      s.src = `https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js?client=${encodeURIComponent(client)}`
      s.onload = () => resolve(true)
      s.onerror = () => resolve(false)
      document.head.append(s)
    })
    return script
  }
  const push = () => (window as unknown as { adsbygoogle: Queue }).adsbygoogle.push({})
  const loaded = () => !!script

  return { choices, choice, network, offered, asking, possible, choose, load, push, loaded }
}
