import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { ApiError } from '../../../../packages/web-core/src/graphql'
import { ProgressSaver, type ProgressUpdate } from '../../app/utils/progress-saver'
import { memoryStore } from '../../../../packages/web-core/tests/memory-store'

beforeEach(() => {
  vi.useFakeTimers()
})
afterEach(() => {
  vi.useRealTimers()
})

describe('ProgressSaver', () => {
  it('debounces and sends only the latest position with the time it happened', async () => {
    const sent: ProgressUpdate[] = []
    let t = 0
    const saver = new ProgressSaver({
      send: async (u) => {
        sent.push(u)
      },
      now: () => new Date(Date.UTC(2026, 0, 1, 0, 0, t)),
    })
    for (let p = 1; p <= 5; p++) {
      t = p
      saver.push('c1', p, false)
      await vi.advanceTimersByTimeAsync(500)
    }
    expect(sent).toHaveLength(0)
    await vi.advanceTimersByTimeAsync(1500)
    expect(sent).toEqual([{ chapterId: 'c1', pageNumber: 5, completed: false, clientUpdatedAt: '2026-01-01T00:00:05.000Z' }])
    expect(saver.status).toBe('saved')
  })

  it('retries transient failures with backoff and survives reloads', async () => {
    const store = memoryStore()
    let fail = true
    const sent: ProgressUpdate[] = []
    const statuses: string[] = []
    const saver = new ProgressSaver({
      store,
      send: async (u) => {
        if (fail) throw new ApiError('offline', { code: 'NETWORK_ERROR' })
        sent.push(u)
      },
      isPermanent: e => e instanceof ApiError && !e.isTransient,
      onStatus: s => statuses.push(s),
    })
    saver.push('c1', 3, false)
    await vi.advanceTimersByTimeAsync(1500)
    expect(saver.status).toBe('retrying')
    expect(store.data.size).toBe(1)

    // "reload": a new saver restores the stored update
    saver.dispose()
    fail = false
    const restored = new ProgressSaver({ store, send: async (u) => {
      sent.push(u)
    } })
    restored.restore()
    await vi.advanceTimersByTimeAsync(0)
    expect(sent.map(u => u.pageNumber)).toEqual([3])
    expect(store.data.size).toBe(0)
    expect(statuses).toContain('retrying')
  })

  it('drops updates rejected permanently', async () => {
    const store = memoryStore()
    const send = vi.fn(async () => {
      throw new ApiError('bad', { code: 'BAD_USER_INPUT' })
    })
    const saver = new ProgressSaver({ store, send, isPermanent: e => e instanceof ApiError && !e.isTransient })
    saver.push('c1', 99, false)
    await saver.flush()
    expect(saver.status).toBe('error')
    expect(saver.hasPending).toBe(false)
    await vi.advanceTimersByTimeAsync(120_000)
    expect(send).toHaveBeenCalledTimes(1)
  })

  it('flush sends immediately with keepalive', async () => {
    const send = vi.fn(async () => {})
    const saver = new ProgressSaver({ send })
    saver.push('c1', 2, true)
    await saver.flush(true)
    expect(send).toHaveBeenCalledWith(expect.objectContaining({ pageNumber: 2, completed: true }), true)
  })

  it('keeps several chapters read offline and sends them in order', async () => {
    const store = memoryStore()
    let offline = true
    const sent: string[] = []
    const make = () => new ProgressSaver({ store, send: async (u) => {
      if (offline) throw new ApiError('offline', { code: 'NETWORK_ERROR' })
      if (u.chapterId === 'gone') throw new ApiError('gone', { code: 'NOT_FOUND' })
      sent.push(`${u.chapterId}:${u.pageNumber}`)
    }, isPermanent: e => e instanceof ApiError && !e.isTransient })
    const saver = make()
    saver.push('c1', 1, false)
    saver.push('gone', 1, false)
    saver.push('c2', 4, false)
    saver.push('c1', 9, true)
    await vi.advanceTimersByTimeAsync(1500)
    expect(saver.status).toBe('retrying')
    expect(saver.unsent('c1')?.pageNumber).toBe(9)
    saver.dispose()

    offline = false
    const later = make()
    later.restore()
    await later.flush()
    expect(sent).toEqual(['c2:4', 'c1:9'])
    expect(later.hasPending).toBe(false)
    expect(store.data.size).toBe(0)

    later.push('c3', 1, false)
    later.reset()
    expect(store.data.size).toBe(0)
  })

  it('restores what an older version saved', async () => {
    const store = memoryStore()
    store.setItem('mt.pendingProgress', JSON.stringify({ chapterId: 'c1', pageNumber: 2, completed: false, clientUpdatedAt: '2026-01-01T00:00:00Z' }))
    const sent: string[] = []
    const saver = new ProgressSaver({ store, send: async (u) => {
      sent.push(u.chapterId)
    } })
    saver.restore()
    await saver.flush()
    expect(sent).toEqual(['c1'])
  })
})
