import { describe, expect, it } from 'vitest'
import { isOlder, parseRelease } from '../../app/utils/app-release'

describe('the Android app offered in the site', () => {
  const good = { version: '0.8.0', file: 'mangytoons-0.8.0.apk', size: 10, sha256: 'a'.repeat(64) }
  it('needs every detail', () => {
    expect(parseRelease({ ...good, extra: 1 })).toEqual(good)
    for (const bad of [null, '<html>', {}, { ...good, file: '../x.apk' }, { ...good, file: 'https://evil.example/x.apk' }, { ...good, size: '10' }, { ...good, sha256: 'x' }]) {
      expect(parseRelease(bad)).toBeNull()
    }
  })
  it('compares versions as numbers, candidates first', () => {
    expect(isOlder('0.9.0', '0.10.0')).toBe(true)
    expect(isOlder('0.10.0', '0.9.9')).toBe(false)
    expect(isOlder('0.8.0', '0.8.0')).toBe(false)
    expect(isOlder('0.8.0-rc.2', '0.8.0')).toBe(true)
    expect(isOlder('0.8.0', '0.8.0-rc.2')).toBe(false)
    expect(isOlder('0.8.0-rc.2', '0.8.0-rc.10')).toBe(true)
  })
})
