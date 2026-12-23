import { CHECK_DOWNLOADS, READER_CHAPTER } from '~/graphql/operations'
import type { ReaderChapter } from '~/graphql/types'
import { SAVER_WIDTH } from '~/utils/reader'
import { downloadStore } from '~/utils/download-store'

const ACCESS = 'mt.access'
const QUEUE = 'mt.download-queue'
const PARALLEL = 3
const RETRY_MS = 30_000
const LIMIT_MS = 10 * 60_000
/** this tab is going through the line, one chapter at a time */
let running = false
let again: ReturnType<typeof setTimeout> | undefined
/** failures of each chapter while online */
const tries = new Map<string, number>()
/** Trying again won't help. */
class Refused extends Error {}
class TooMany extends Error {}
/** grows when everything is erased: what was being downloaded is dropped */
let round = 0

/** Chapters kept in this browser for offline reading (subscribers). */
export function useDownloads() {
  const api = useApi()
  const { user } = useSession()
  const settings = useReaderSettings()
  const toast = useUiToast()
  const base = apiBaseUrl(useRuntimeConfig().public.apiUrl)
  const items = useState<Download[]>('downloads', () => [])
  /** share of each chapter already here, while it comes */
  const coming = useState<Record<string, number>>('downloads-coming', () => ({}))
  /** the line: what comes now is the first */
  const waiting = useState<Waiting[]>('downloads-line', () => [])
  /** why the line stopped, for the person */
  const paused = useState<string>('downloads-paused', () => '')
  /** end of the subscription, as last seen online */
  const accessUntil = useState<string | null>('downloads-access', () => localStorage.getItem(ACCESS))
  const total = computed(() => items.value.reduce((n, d) => n + d.size, 0))

  const has = (id: string) => items.value.some(d => d.id === id)

  async function load() {
    const me = user.value?.id
    if (!me) return
    const all = await downloadStore.all()
    const stale = all.filter(d => isStale(d, me)).map(d => d.id)
    if (stale.length) await downloadStore.remove(stale)
    items.value = all.filter(d => !stale.includes(d.id))
  }

  /** Online: what may stay. Deletes the rest. */
  async function sync() {
    if (!items.value.length) return
    const all = items.value.map(d => d.id)
    // up to 500 are asked about at once
    for (let i = 0; i < all.length; i += 500) {
      const ids = all.slice(i, i + 500)
      const { checkDownloads: c } = await api.request<{ checkDownloads: { accessUntil: string | null, allowed: string[] } }>(CHECK_DOWNLOADS, { ids })
      accessUntil.value = c.accessUntil
      if (c.accessUntil) localStorage.setItem(ACCESS, c.accessUntil)
      else localStorage.removeItem(ACCESS)
      await remove(ids.filter(id => !c.allowed.includes(id)))
    }
    if (items.value.length) keepScreens()
  }

  /** The screens to read offline come in files of their own: has them cached. */
  function keepScreens() {
    void Promise.all(['/downloads', '/ler/x'].map(p => preloadRouteComponents(p))).catch(() => undefined)
  }

  async function page(chapter: string, number: number): Promise<Blob> {
    const res = await fetch(`${base}/downloads/${chapter}/${number}${settings.value.saveData ? `?width=${SAVER_WIDTH}` : ''}`, { headers: { authorization: `Bearer ${await api.token()}` } })
    if (res.status === 429) throw new TooMany()
    if (res.status === 403 || res.status === 404) throw new Refused('Este capítulo não pode ser baixado.')
    if (!res.ok) throw new Error(`download: ${res.status}`)
    return res.blob()
  }

  async function fetchChapter(id: string, wanted: () => boolean) {
    coming.value = { ...coming.value, [id]: 0 }
    const { chapter } = await api.request<{ chapter: ReaderChapter | null }>(READER_CHAPTER, { id })
    if (!chapter?.work || !chapter.pages.length || !user.value) throw new Refused('Este capítulo não pode ser baixado.')
    const images: Blob[] = []
    let next = 0
    let done = 0
    let failed = false
    await Promise.all(Array.from({ length: PARALLEL }, async () => {
      while (next < chapter.pages.length && wanted() && !failed) {
        const i = next++
        images[i] = await page(id, chapter.pages[i]!.number).catch((e: unknown) => {
          failed = true
          throw e
        })
        if (failed || !wanted()) return
        coming.value = { ...coming.value, [id]: ++done / chapter.pages.length }
      }
    }))
    if (!wanted()) return
    const d: Download = {
      id,
      userId: user.value.id,
      // signed addresses don't last, and are not needed
      chapter: { ...chapter, work: { ...chapter.work, cover: null }, pages: chapter.pages.map(p => ({ number: p.number, image: { url: '', width: p.image.width, height: p.image.height } })) },
      size: images.reduce((n, b) => n + b.size, 0),
      savedAt: Date.now(),
    }
    await downloadStore.save(d, images)
    items.value = [...items.value.filter(x => x.id !== id), d]
  }

  /** In the browser, so it goes on when the site or the app opens again. */
  function setLine(next: Waiting[]) {
    waiting.value = next
    if (next.length) localStorage.setItem(QUEUE, JSON.stringify({ userId: user.value?.id, items: next }))
    else localStorage.removeItem(QUEUE)
  }
  const leave = (id: string) => setLine(waiting.value.filter(w => w.id !== id))

  /** Puts chapters at the end of the line. */
  function add(chapters: Waiting[]) {
    const fresh = chapters.filter(c => !has(c.id) && !waiting.value.some(w => w.id === c.id))
    if (!fresh.length) return
    setLine([...waiting.value, ...fresh])
    run()
  }

  function cancel(ids?: string[]) {
    setLine(ids ? waiting.value.filter(w => !ids.includes(w.id)) : [])
    if (!waiting.value.length) paused.value = ''
  }

  /** What was left in the line, when the page opens or the internet returns. */
  function resume() {
    waiting.value = parseLine(localStorage.getItem(QUEUE), user.value?.id)
    run()
  }

  function run() {
    clearTimeout(again)
    if (running || !waiting.value.length || !user.value) return
    if (!navigator.onLine) {
      paused.value = 'Sem internet. Continua sozinho quando ela voltar.'
      return
    }
    running = true
    paused.value = ''
    // one tab at a time; the others only watch
    const lock = navigator.locks?.request('mt-downloads', { ifAvailable: true }, async l => l && drain()) ?? drain()
    lock.catch(() => undefined).finally(() => {
      running = false
      // added after the last look at the line
      if (waiting.value.length && !paused.value) again = setTimeout(run, RETRY_MS)
    })
  }

  async function drain() {
    const refused: { label: string, why: string }[] = []
    let last: Waiting | undefined
    while ((last = waiting.value[0])) {
      const { id, label } = last
      const mine = round
      try {
        if (!has(id)) await fetchChapter(id, () => mine === round && waiting.value.some(w => w.id === id))
        leave(id)
        tries.delete(id)
        // without the end of the subscription it can't be read offline
        if (!accessUntil.value) await sync().catch(() => undefined)
        // asks the browser not to erase it when space runs low
        void navigator.storage?.persist?.().catch(() => false)
      }
      catch (e) {
        // cancelled or signed out meanwhile
        if (mine !== round || !waiting.value.some(w => w.id === id)) continue
        const n = (tries.get(id) ?? 0) + 1
        if (e instanceof DOMException && e.name === 'QuotaExceededError') paused.value = 'Falta espaço neste aparelho. Apague alguns downloads.'
        else if (e instanceof Refused) {
          refused.push({ label, why: e.message })
          leave(id)
          continue
        }
        else if (e instanceof TooMany) {
          paused.value = 'Muitos downloads em pouco tempo. Continua sozinho daqui a pouco.'
          again = setTimeout(run, LIMIT_MS)
        }
        else if (navigator.onLine && n >= 3) {
          refused.push({ label, why: 'O download falhou três vezes.' })
          tries.delete(id)
          leave(id)
          continue
        }
        else {
          if (navigator.onLine) tries.set(id, n)
          paused.value = 'A conexão falhou. Tenta de novo sozinho daqui a pouco.'
          again = setTimeout(run, RETRY_MS)
        }
        break
      }
      finally {
        const { [id]: _, ...rest } = coming.value
        coming.value = rest
      }
    }
    if (refused.length === 1) toast.push({ title: `${refused[0]!.label} não foi baixado`, description: refused[0]!.why, tone: 'danger' })
    else if (refused.length) toast.push({ title: `${refused.length} capítulos não foram baixados`, description: refused[0]!.why, tone: 'danger' })
    // when it may stay, and until when
    await sync()
  }

  async function remove(ids: string[]) {
    if (!ids.length) return
    await downloadStore.remove(ids)
    items.value = items.value.filter(d => !ids.includes(d.id))
  }

  /** Signing out: nothing stays. */
  async function wipe() {
    // nothing was ever kept: doesn't even create the database
    if (!localStorage.getItem(ACCESS) && !items.value.length && !localStorage.getItem(QUEUE)) return
    round++
    clearTimeout(again)
    cancel()
    items.value = []
    accessUntil.value = null
    localStorage.removeItem(ACCESS)
    await downloadStore.clear()
  }

  /** The chapter with local images (null: not here, or no longer allowed). Release the addresses after use. */
  async function open(id: string): Promise<ReaderChapter | null> {
    await ready
    const d = items.value.find(x => x.id === id)
    if (!d || !user.value || isStale(d, user.value.id) || !accessOn(accessUntil.value)) return null
    const images = await downloadStore.images(id)
    if (images.length !== d.chapter.pages.length) return null
    return { ...d.chapter, pages: d.chapter.pages.map((p, i) => ({ ...p, image: { ...p.image, url: URL.createObjectURL(images[i]!) } })) }
  }

  return { items, coming, waiting, paused, total, accessUntil, has, load: () => (ready = load()), sync, add, cancel, resume, remove, wipe, open }
}
/** the list was read from the browser */
let ready: Promise<void> = Promise.resolve()
