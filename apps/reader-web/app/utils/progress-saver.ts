/**
 * Debounced, failure-tolerant saving of reading progress.
 *
 * - Only the latest position is kept; it is sent after `delayMs` of quiet.
 * - The timestamp is taken when the reader moves (not when sending), so the
 *   server's last-writer-wins policy orders updates correctly across devices.
 * - Failed sends are retried with exponential backoff; the pending update is
 *   persisted so it survives reloads and offline periods.
 */
import type { KeyValueStore } from '#web-core/session-store'

export interface ProgressUpdate {
  chapterId: string
  pageNumber: number
  completed: boolean
  clientUpdatedAt: string
}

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
  private pending: ProgressUpdate | null = null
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

  /** Records a new position; replaces any unsent one. */
  push(chapterId: string, pageNumber: number, completed: boolean): void {
    this.pending = { chapterId, pageNumber, completed, clientUpdatedAt: this.o.now().toISOString() }
    this.persist()
    this.attempt = 0
    this.setStatus('pending')
    this.schedule(this.o.delayMs)
  }

  /** Sends a position saved by a previous visit, if any. */
  restore(): void {
    const raw = this.o.store?.getItem(this.o.storageKey)
    if (!raw || this.pending) return
    try {
      this.pending = JSON.parse(raw) as ProgressUpdate
      this.schedule(0)
    }
    catch {
      this.o.store?.removeItem(this.o.storageKey)
    }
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
    return this.pending !== null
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
    if (this.inFlight) {
      await this.inFlight
      if (!this.pending) return
    }
    const update = this.pending
    if (!update) return
    this.setStatus('saving')
    this.inFlight = (async () => {
      try {
        await this.o.send(update, keepalive)
        if (this.pending === update) {
          this.pending = null
          this.persist()
          this.setStatus('saved')
        }
        this.attempt = 0
      }
      catch (e) {
        if (this.o.isPermanent?.(e)) {
          if (this.pending === update) {
            this.pending = null
            this.persist()
          }
          this.setStatus('error')
          return
        }
        this.attempt += 1
        this.setStatus('retrying')
        const backoff = Math.min(this.o.maxBackoffMs, 2000 * 2 ** (this.attempt - 1))
        this.schedule(backoff)
      }
    })()
    try {
      await this.inFlight
    }
    finally {
      this.inFlight = null
    }
    // a newer position arrived while sending
    if (this.pending && this.pending !== update && !this.timer) this.schedule(this.o.delayMs)
  }

  private persist(): void {
    if (!this.o.store) return
    if (this.pending) this.o.store.setItem(this.o.storageKey, JSON.stringify(this.pending))
    else this.o.store.removeItem(this.o.storageKey)
  }

  private setStatus(s: SaveStatus): void {
    this.status = s
    this.o.onStatus?.(s)
  }
}
