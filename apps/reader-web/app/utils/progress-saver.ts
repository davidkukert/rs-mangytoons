/**
 * Debounced, failure-tolerant saving of reading progress.
 *
 * - Only the latest position of each chapter is kept, in reading order (several
 *   chapters may be read offline); it is sent after `delayMs` of quiet.
 * - The timestamp is taken when the reader moves (not when sending), so the
 *   server's last-writer-wins policy orders updates correctly across devices.
 * - Failed sends are retried with exponential backoff; the pending updates are
 *   persisted so they survive reloads and offline periods.
 */
import type { KeyValueStore } from '#web-core/session-store'

export interface ProgressUpdate {
  chapterId: string
  pageNumber: number
  completed: boolean
  clientUpdatedAt: string
}

/** Chapters read offline and not sent yet. */
const MAX_QUEUE = 200

export type SaveStatus = 'idle' | 'pending' | 'saving' | 'saved' | 'retrying' | 'error'

export interface ProgressSaverOptions {
  send: (u: ProgressUpdate, keepalive: boolean) => Promise<void>
  /** Errors that must not be retried (e.g. validation). */
  isPermanent?: (e: unknown) => boolean
  delayMs?: number
  maxBackoffMs?: number
  store?: KeyValueStore
  storageKey?: string
  now?: () => Date
  onStatus?: (s: SaveStatus) => void
}

export class ProgressSaver {
  private queue: ProgressUpdate[] = []
  private timer: ReturnType<typeof setTimeout> | null = null
  private inFlight: Promise<void> | null = null
  private attempt = 0
  private readonly o: Required<Omit<ProgressSaverOptions, 'store' | 'onStatus' | 'isPermanent'>>
    & Pick<ProgressSaverOptions, 'store' | 'onStatus' | 'isPermanent'>

  status: SaveStatus = 'idle'

  constructor(opts: ProgressSaverOptions) {
    this.o = {
      delayMs: 1500,
      maxBackoffMs: 60_000,
      storageKey: 'mt.pendingProgress',
      now: () => new Date(),
      ...opts,
    }
  }

  /** Records a new position; replaces the unsent one of the same chapter. */
  push(chapterId: string, pageNumber: number, completed: boolean): void {
    const update = { chapterId, pageNumber, completed, clientUpdatedAt: this.o.now().toISOString() }
    this.queue = [...this.queue.filter(u => u.chapterId !== chapterId), update].slice(-MAX_QUEUE)
    this.persist()
    this.attempt = 0
    this.setStatus('pending')
    this.schedule(this.o.delayMs)
  }

  /** Sends what was saved by a previous visit, if any. */
  restore(): void {
    const raw = this.o.store?.getItem(this.o.storageKey)
    if (!raw || this.queue.length) return
    try {
      // one alone: written by an older version
      this.queue = [JSON.parse(raw) as ProgressUpdate | ProgressUpdate[]].flat()
      this.schedule(0)
    }
    catch {
      this.o.store?.removeItem(this.o.storageKey)
    }
  }

  /** Forgets everything (signed out). */
  reset(): void {
    this.clearTimer()
    this.queue = []
    this.persist()
    this.setStatus('idle')
  }

  /** The unsent position in a chapter. */
  unsent(chapterId: string): ProgressUpdate | undefined {
    return this.queue.find(u => u.chapterId === chapterId)
  }

  /** Sends immediately (e.g. on page hide or leaving the reader). */
  flush(keepalive = false): Promise<void> {
    this.clearTimer()
    return this.sendNow(keepalive)
  }

  dispose(): void {
    this.clearTimer()
  }

  get hasPending(): boolean {
    return this.queue.length > 0
  }

  private schedule(ms: number): void {
    this.clearTimer()
    this.timer = setTimeout(() => {
      this.timer = null
      void this.sendNow(false)
    }, ms)
  }

  private clearTimer(): void {
    if (this.timer) clearTimeout(this.timer)
    this.timer = null
  }

  private async sendNow(keepalive: boolean): Promise<void> {
    while (this.inFlight) await this.inFlight
    const updates = [...this.queue]
    if (!updates.length) return
    this.setStatus('saving')
    this.inFlight = this.sendAll(updates, keepalive)
    try {
      await this.inFlight
    }
    finally {
      this.inFlight = null
    }
    // a newer position arrived while sending
    if (this.queue.some(u => !updates.includes(u)) && !this.timer) this.schedule(this.o.delayMs)
  }

  /** The oldest first; stops at the first failure worth retrying. */
  private async sendAll(updates: ProgressUpdate[], keepalive: boolean): Promise<void> {
    let status: SaveStatus = 'saved'
    for (const update of updates) {
      if (!this.queue.includes(update)) continue
      try {
        await this.o.send(update, keepalive)
        this.attempt = 0
      }
      catch (e) {
        if (!this.o.isPermanent?.(e)) {
          this.attempt += 1
          this.setStatus('retrying')
          this.schedule(Math.min(this.o.maxBackoffMs, 2000 * 2 ** (this.attempt - 1)))
          return
        }
        status = 'error'
      }
      this.queue = this.queue.filter(u => u !== update)
      this.persist()
    }
    if (!this.queue.length) this.setStatus(status)
  }

  private persist(): void {
    if (!this.o.store) return
    if (this.queue.length) this.o.store.setItem(this.o.storageKey, JSON.stringify(this.queue))
    else this.o.store.removeItem(this.o.storageKey)
  }

  private setStatus(s: SaveStatus): void {
    this.status = s
    this.o.onStatus?.(s)
  }
}
