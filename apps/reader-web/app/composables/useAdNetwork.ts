const KEY = 'mt.anuncios'
type Choice = 'yes' | 'no'
type Queue = unknown[] & { requestNonPersonalizedAds?: number }

let script: Promise<boolean> | undefined

/** What the person said about ads of the network, kept in this browser. */
function read(): Choice | null {
  try {
    const v = localStorage.getItem(KEY)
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

/** Google AdSense: nothing of it loads before the person accepts. */
export function useAdNetwork() {
  const choice = useState<Choice | null>('ad-choice', read)
  /** a page had room for the network: worth asking */
  const offered = useState('ad-offered', () => false)
  /** asked again, from the footer or the profile */
  const asking = useState('ad-asking', () => false)
  const possible = () => !isApp() && pageAllows()

  function choose(c: Choice) {
    choice.value = c
    asking.value = false
    try {
      localStorage.setItem(KEY, c)
    }
    catch { /* storage blocked: asked again next time */ }
    if (c === 'yes') return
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

  return { choice, offered, asking, possible, choose, load, push, loaded }
}
