import { CHECK_DOWNLOADS, READER_CHAPTER } from '~/graphql/operations'
import type { ReaderChapter } from '~/graphql/types'
import { ApiError } from '#web-core/graphql'
import { SAVER_WIDTH } from '~/utils/reader'
import { downloadStore } from '~/utils/download-store'

const ACCESS = 'mt.access'
const QUEUE = 'mt.download-queue'
/** the chapter with only some pages here: one at a time */
const PART = 'mt.download-part'
const PARALLEL = 3
/** A page that takes longer is asked for again. */
const PAGE_TIMEOUT_MS = 60_000
const RETRY_MS = 30_000
const LIMIT_MS = 10 * 60_000
/** this tab is going through the line, one chapter at a time */
let running = false
let again: ReturnType<typeof setTimeout> | undefined
/** too many downloads: not before this, unless the person asks */
let notBefore = 0
/** failures of each chapter with the server working */
const tries = new Map<string, number>()
/** Trying again won't help. */
class Refused extends Error {}
class TooMany extends Error {}
/** The server answers, but not this. */
class Broken extends Error {}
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
  const accessUntil = useState<string | null>('downloads-access', () => (import.meta.client ? localStorage.getItem(ACCESS) : null))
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
    const res = await fetch(`${base}/downloads/${chapter}/${number}${settings.value.saveData ? `?width=${SAVER_WIDTH}` : ''}`, { headers: { authorization: `Bearer ${await api.token()}` }, signal: AbortSignal.timeout(PAGE_TIMEOUT_MS) })
    if (res.status === 429) throw new TooMany()
    if (res.status === 403 || res.status === 404) throw new Refused('Este capítulo não pode ser baixado.')
    if (res.status === 500) throw new Broken()
    if (!res.ok) throw new Error(`download: ${res.status}`)
    return res.blob()
  }

  /** Forgets the pages of a chapter that was not finished. */
  async function dropPart(unless?: string) {
    const [id, ...what] = (localStorage.getItem(PART) ?? '').split('\n')
    if (!id || [id, ...what].join('\n') === unless) return
    if (!has(id)) await downloadStore.remove([id])
    localStorage.removeItem(PART)
  }

  async function fetchChapter(id: string, wanted: () => boolean) {
    coming.value = { ...coming.value, [id]: 0 }
    const { chapter } = await api.request<{ chapter: ReaderChapter | null }>(READER_CHAPTER, { id })
    if (!chapter?.work || !chapter.pages.length || !user.value) throw new Refused('Este capítulo não pode ser baixado.')
    // goes on from the pages already here, if they are still the same ones
    const part = [id, String(settings.value.saveData), ...chapter.pages.map(p => p.image.url.split('?')[0])].join('\n')
    await dropPart(part)
    localStorage.setItem(PART, part)
    const here = new Set(await downloadStore.positions(id))
    const missing = chapter.pages.map((_, i) => i).filter(i => !here.has(i))
    let next = 0
    let done = here.size
    coming.value = { ...coming.value, [id]: done / chapter.pages.length }
    let failed = false
    // the pages on their way still count when one fails
    const ends = await Promise.allSettled(Array.from({ length: PARALLEL }, async () => {
      while (next < missing.length && wanted() && !failed) {
        const i = missing[next++]!
        try {
          const image = await page(id, chapter.pages[i]!.number)
          if (!wanted()) return
          await downloadStore.savePage(id, i, image)
        }
        catch (e) {
          failed = true
          throw e
        }
        coming.value = { ...coming.value, [id]: ++done / chapter.pages.length }
      }
    }))
    if (!wanted()) return dropPart()
    const bad = ends.find(e => e.status === 'rejected')
    if (bad) throw bad.reason
    const images = await downloadStore.images(id)
    if (images.length !== chapter.pages.length) return dropPart().then(() => Promise.reject(new Error('download: pages missing')))
    const d: Download = {
      id,
      userId: user.value.id,
      // signed addresses don't last, and are not needed
      chapter: { ...chapter, work: { ...chapter.work, cover: null }, pages: chapter.pages.map(p => ({ number: p.number, image: { url: '', width: p.image.width, height: p.image.height } })) },
      size: images.reduce((n, b) => n + b.size, 0),
      savedAt: Date.now(),
    }
    await downloadStore.save(d)
    localStorage.removeItem(PART)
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
    // while it comes, who is bringing it cleans up
    const part = localStorage.getItem(PART)?.split('\n')[0]
    if (!running && !waiting.value.some(w => w.id === part)) dropPart().catch(() => undefined)
  }

  /** What was left in the line, when the page opens or the internet returns. */
  function resume() {
    waiting.value = parseLine(localStorage.getItem(QUEUE), user.value?.id)
    run()
  }

  /** On return: without insisting when there were too many. */
  function wake() {
    if (Date.now() >= notBefore) resume()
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
        if (mine !== round || !waiting.value.some(w => w.id === id)) {
          await dropPart().catch(() => undefined)
          continue
        }
        const n = (tries.get(id) ?? 0) + 1
        // without a server nothing is wrong with the chapter: it waits
        const broken = e instanceof Broken || (e instanceof ApiError && e.code === 'INTERNAL_SERVER_ERROR')
        if (e instanceof DOMException && e.name === 'QuotaExceededError') paused.value = 'Falta espaço neste aparelho. Apague alguns downloads.'
        else if (e instanceof Refused) {
          refused.push({ label, why: e.message })
          leave(id)
          await dropPart().catch(() => undefined)
          continue
        }
        else if (e instanceof TooMany) {
          paused.value = 'Muitos downloads em pouco tempo. Continua sozinho daqui a pouco.'
          notBefore = Date.now() + LIMIT_MS
          again = setTimeout(run, LIMIT_MS)
        }
        else if (broken && n >= 3) {
          refused.push({ label, why: 'O download falhou três vezes.' })
          tries.delete(id)
          leave(id)
          await dropPart().catch(() => undefined)
          continue
        }
        else {
          if (broken) tries.set(id, n)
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
    localStorage.removeItem(PART)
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

  return { items, coming, waiting, paused, total, accessUntil, has, load: () => (ready = load()), sync, add, cancel, resume, wake, remove, wipe, open }
}
/** the list was read from the browser */
let ready: Promise<void> = Promise.resolve()
