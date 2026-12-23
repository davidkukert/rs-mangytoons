import { afterEach, describe, expect, it, vi } from 'vitest'
import { copyText, isApp, isPagePath, native, saveFile } from '../../app/utils/native'

afterEach(() => vi.unstubAllGlobals())

describe('the Android app', () => {
  it('is only there with its bridge', async () => {
    vi.stubGlobal('window', {})
    expect(isApp()).toBe(false)
    const nativePromise = vi.fn(async () => ({ saved: false }))
    vi.stubGlobal('window', { Capacitor: { isNativePlatform: () => true, nativePromise } })
    expect(isApp()).toBe(true)
    await copyText('x')
    expect(await saveFile('a.json', 'application/json', '{}')).toBe(false)
    await native('openedAt')
    expect(nativePromise.mock.calls).toEqual([
      ['Mangytoons', 'copy', { text: 'x' }],
      ['Mangytoons', 'saveFile', { name: 'a.json', type: 'application/json', text: '{}' }],
      ['Mangytoons', 'openedAt', {}],
    ])
  })

  it('opens only pages of the reader', () => {
    expect(['/ler/1?comentario=2', '/'].every(isPagePath)).toBe(true)
    expect(['//evil.example', '/\\evil.example', 'https://evil.example', '', undefined, 3].some(isPagePath)).toBe(false)
  })
})
