/** Downloaded chapters in IndexedDB: the list, and the images apart. */
import type { Download } from './downloads'

const NAME = 'mt-downloads'
let opening: Promise<IDBDatabase> | null = null

function open(): Promise<IDBDatabase> {
  opening ??= new Promise<IDBDatabase>((resolve, reject) => {
    const req = indexedDB.open(NAME, 1)
    req.onupgradeneeded = () => {
      req.result.createObjectStore('chapters', { keyPath: 'id' })
      req.result.createObjectStore('pages')
    }
    req.onsuccess = () => resolve(req.result)
    req.onerror = () => reject(req.error)
  }).catch((e: unknown) => {
    opening = null
    throw e
  })
  return opening
}

/** Runs `fn` in one transaction: all of it is kept, or nothing. */
async function run<T>(mode: IDBTransactionMode, fn: (t: IDBTransaction) => IDBRequest<T> | null): Promise<T | undefined> {
  const db = await open()
  return new Promise((resolve, reject) => {
    const t = db.transaction(['chapters', 'pages'], mode)
    const req = fn(t)
    t.oncomplete = () => resolve(req?.result)
    t.onerror = t.onabort = () => reject(t.error)
  })
}
/** Every page of the chapter. */
const pages = (id: string) => IDBKeyRange.bound([id, 0], [id, Infinity])

export const downloadStore = {
  all: async () => (await run<Download[]>('readonly', t => t.objectStore('chapters').getAll() as IDBRequest<Download[]>)) ?? [],
  images: async (id: string) => (await run<Blob[]>('readonly', t => t.objectStore('pages').getAll(pages(id)) as IDBRequest<Blob[]>)) ?? [],
  save: (d: Download, images: Blob[]) => run('readwrite', (t) => {
    t.objectStore('chapters').put(d)
    images.forEach((b, i) => t.objectStore('pages').put(b, [d.id, i]))
    return null
  }),
  remove: (ids: string[]) => run('readwrite', (t) => {
    for (const id of ids) {
      t.objectStore('chapters').delete(id)
      t.objectStore('pages').delete(pages(id))
    }
    return null
  }),
  clear: () => run('readwrite', (t) => {
    t.objectStore('chapters').clear()
    t.objectStore('pages').clear()
    return null
  }),
}
