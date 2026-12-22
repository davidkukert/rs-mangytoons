import { describe, expect, it } from 'vitest'
import { keyBytes, sameKey } from '../../app/utils/push'

describe('push key', () => {
  it('reads base64url and compares', () => {
    expect([...keyBytes('-_8B')]).toEqual([251, 255, 1])
    expect(sameKey(new Uint8Array([251, 255, 1]).buffer, '-_8B')).toBe(true)
    expect(sameKey(new Uint8Array([251, 255, 2]).buffer, '-_8B')).toBe(false)
    expect(sameKey(null, '-_8B')).toBe(false)
  })
})
