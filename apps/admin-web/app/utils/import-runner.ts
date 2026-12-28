/** Sends one reviewed chapter, resuming after failures without duplicating pages. */
import type { ImportPage } from './import'
import { batchFiles, isTooSlow, pace as sharedPace } from './upload'

export interface ImportTarget {
  number: number
  title: string
  volumeId: string | null
  language: string
}

/** Survives between attempts: where to continue from. */
export interface ImportProgress {
  chapterId: string | null
  /** pages the API confirmed */
  sent: number
}

export interface ImportApi {
  create: (t: ImportTarget) => Promise<string>
  /** a chapter this import created but whose response was lost */
  findCreated: (t: ImportTarget) => Promise<string | null>
  pageCount: (chapterId: string) => Promise<number>
  /** appends pages; must fail if the chapter does not have `expected` pages */
  send: (chapterId: string, files: { name: string, blob: Blob }[], expected: number, onProgress: (loaded: number, total: number) => void) => Promise<void>
  isTransient: (e: unknown) => boolean
  isConflict: (e: unknown) => boolean
  wait: (ms: number) => Promise<void>
}

/** Pauses before each new attempt after a connection failure. */
export const RETRY_DELAYS = [1000, 3000, 8000]

export async function importChapter(
  api: ImportApi,
  target: ImportTarget,
  pages: ImportPage[],
  progress: ImportProgress,
  /** pages sent, with a fraction for the batch on its way */
  onProgress: (pages: number) => void,
  pace = sharedPace,
): Promise<void> {
  /** Repeats `step` after connection failures; `step` must check what was already done. */
  async function persist<T>(step: () => Promise<T>): Promise<T> {
    for (let attempt = 0; ; attempt++) {
      try {
        return await step()
      }
      catch (e) {
        const delay = RETRY_DELAYS[attempt]
        if (!api.isTransient(e) || delay === undefined) throw e
        await api.wait(delay)
      }
    }
  }

  let creating = false
  progress.chapterId ??= await persist(async () => {
    const lost = creating ? await api.findCreated(target) : null
    if (lost) return lost
    creating = true
    return api.create(target)
  })
  const id = progress.chapterId

  // the last answer of a previous attempt may have been lost
  progress.sent = await persist(() => api.pageCount(id))
  if (progress.sent > pages.length) throw new Error('O capítulo tem mais páginas do que o arquivo. Confira-o no editor.')

  while (progress.sent < pages.length) {
    onProgress(progress.sent)
    const batch = batchFiles(pages.slice(progress.sent), pace.files)[0]!
    const start = progress.sent
    // one batch in memory at a time
    const files: { name: string, blob: Blob }[] = []
    for (const p of batch) files.push({ name: p.name, blob: await p.read() })
    let doubt = false
    const send = () => persist(async () => {
      if (doubt && await api.pageCount(id) === start + batch.length) return
      try {
        await api.send(id, files, start, (loaded, total) => onProgress(start + (total ? loaded / total : 0) * batch.length))
      }
      catch (e) {
        // the first copy arrived while this one was on its way
        if (doubt && api.isConflict(e) && await api.pageCount(id) === start + batch.length) return
        doubt = true
        throw e
      }
    })
    try {
      await send()
    }
    catch (e) {
      if (isTooSlow(e) && pace.slowDown(batch.length)) continue
      throw e
    }
    progress.sent = start + batch.length
  }
  onProgress(progress.sent)
}
