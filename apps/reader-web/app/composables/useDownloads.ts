import { CHECK_DOWNLOADS, READER_CHAPTER } from '~/graphql/operations'
import type { ReaderChapter } from '~/graphql/types'
import { SAVER_WIDTH } from '~/utils/reader'
import { downloadStore } from '~/utils/download-store'

const ACCESS = 'mt.access'
const PARALLEL = 3
/** chapters waiting, one at a time */
let line: Promise<unknown> = Promise.resolve()
/** grows when everything is erased: what was being downloaded is dropped */
let round = 0

/** Chapters kept in this browser for offline reading (subscribers). */
export function useDownloads() {
  const api = useApi()
  const { user } = useSession()
  const settings = useReaderSettings()
  const base = apiBaseUrl(useRuntimeConfig().public.apiUrl)
  const items = useState<Download[]>('downloads', () => [])
  /** share of each chapter already here, while it comes */
  const coming = useState<Record<string, number>>('downloads-coming', () => ({}))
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
    // up to 500 are asked about at once; far more than anyone keeps for 30 days
    const ids = items.value.map(d => d.id).slice(0, 500)
    const { checkDownloads: c } = await api.request<{ checkDownloads: { accessUntil: string | null, allowed: string[] } }>(CHECK_DOWNLOADS, { ids })
    accessUntil.value = c.accessUntil
    if (c.accessUntil) localStorage.setItem(ACCESS, c.accessUntil)
    else localStorage.removeItem(ACCESS)
    await remove(ids.filter(id => !c.allowed.includes(id)))
    if (items.value.length) keepScreens()
  }

  /** The screens to read offline come in files of their own: has them cached. */
  function keepScreens() {
    void Promise.all(['/downloads', '/ler/x'].map(p => preloadRouteComponents(p))).catch(() => undefined)
  }

  async function page(chapter: string, number: number): Promise<Blob> {
    const res = await fetch(`${base}/downloads/${chapter}/${number}${settings.value.saveData ? `?width=${SAVER_WIDTH}` : ''}`, { headers: { authorization: `Bearer ${await api.token()}` } })
    if (!res.ok) throw new Error(res.status === 429 ? 'Muitos downloads em pouco tempo. Tente mais tarde.' : res.status === 403 || res.status === 404 ? 'Este capítulo não pode ser baixado.' : 'O download falhou. Tente de novo.')
    return res.blob()
  }

  async function fetchChapter(id: string, mine: number) {
    const { chapter } = await api.request<{ chapter: ReaderChapter | null }>(READER_CHAPTER, { id })
    if (!chapter?.work || !chapter.pages.length || !user.value) throw new Error('Este capítulo não pode ser baixado.')
    const images: Blob[] = []
    let next = 0
    let done = 0
    await Promise.all(Array.from({ length: PARALLEL }, async () => {
      while (next < chapter.pages.length && mine === round) {
        const i = next++
        images[i] = await page(id, chapter.pages[i]!.number)
        coming.value = { ...coming.value, [id]: ++done / chapter.pages.length }
      }
    }))
    if (mine !== round) return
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

  /** Waits for its turn; rejects with something to tell the person. */
  function add(id: string): Promise<void> {
    if (has(id) || id in coming.value) return Promise.resolve()
    const mine = round
    coming.value = { ...coming.value, [id]: 0 }
    const task = line.then(async () => {
      try {
        if (mine !== round) return
        await fetchChapter(id, mine)
        await sync()
        // asks the browser not to erase it when space runs low
        void navigator.storage?.persist?.().catch(() => false)
      }
      catch (e) {
        if (e instanceof DOMException && e.name === 'QuotaExceededError') throw new Error('Falta espaço neste aparelho. Apague alguns downloads.', { cause: e })
        throw e
      }
      finally {
        const { [id]: _, ...rest } = coming.value
        coming.value = rest
      }
    })
    line = task.catch(() => undefined)
    return task
  }

  async function remove(ids: string[]) {
    if (!ids.length) return
    await downloadStore.remove(ids)
    items.value = items.value.filter(d => !ids.includes(d.id))
  }

  /** Signing out: nothing stays. */
  async function wipe() {
    // nothing was ever kept: doesn't even create the database
    if (!localStorage.getItem(ACCESS) && !items.value.length && !Object.keys(coming.value).length) return
    round++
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

  return { items, coming, total, accessUntil, has, load: () => (ready = load()), sync, add, remove, wipe, open }
}
/** the list was read from the browser */
let ready: Promise<void> = Promise.resolve()
