import { afterEach, describe, expect, it, vi } from 'vitest'
import { dismissNotices } from '../../app/utils/dismiss-notices'
import { pushPath, type NotificationItem } from '../../app/utils/notifications'

afterEach(() => vi.unstubAllGlobals())

describe('dismissNotices', () => {
  it('closes in the browser the ones of the pages, or all', async () => {
    const notices = ['/ler/a', '/ler/b'].map(tag => ({ tag, close: vi.fn() }))
    vi.stubGlobal('window', {})
    vi.stubGlobal('navigator', { serviceWorker: { getRegistration: async () => ({ getNotifications: async () => notices }) } })
    await dismissNotices(['/ler/b', '/ler/c'])
    expect(notices.map(n => n.close.mock.calls.length)).toEqual([0, 1])
    await dismissNotices()
    expect(notices.map(n => n.close.mock.calls.length)).toEqual([1, 2])
  })

  it('asks the app, and nobody notices when it fails or there is nothing', async () => {
    const nativePromise = vi.fn().mockRejectedValue(new Error('old app'))
    vi.stubGlobal('window', { Capacitor: { isNativePlatform: () => true, nativePromise } })
    await dismissNotices(['/ler/a'])
    expect(nativePromise).toHaveBeenCalledWith('Mangytoons', 'clearNotices', { paths: ['/ler/a'] })
    vi.stubGlobal('window', {})
    vi.stubGlobal('navigator', {})
    await dismissNotices()
  })
})

it('knows the page of each push message', () => {
  const at = (n: object) => pushPath({ list: null, chapter: null, commentId: null, ...n } as unknown as NotificationItem)
  expect(at({ kind: 'NEW_CHAPTER', chapter: { id: 'c' } })).toBe('/ler/c')
  expect(at({ kind: 'NEW_LIST', list: { id: 'l' } })).toBe('/listas/l')
  expect(at({ kind: 'COMMENT_REPLY', list: { id: 'l' }, commentId: 'm' })).toBe('/listas/l?comentario=m')
  expect(at({ kind: 'COMMENT_REPLY', chapter: { id: 'c' }, commentId: 'm' })).toBe('/ler/c?comentario=m')
  expect(at({ kind: 'ACCESS_ENDING' })).toBe('/assinatura')
  expect(at({ kind: 'REPORT_RESOLVED', chapter: { id: 'c' } })).toBeNull()
})
