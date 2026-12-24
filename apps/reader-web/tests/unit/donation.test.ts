import { afterEach, describe, expect, it } from 'vitest'
import { centsOf, keepDonation, keptDonation } from '../../app/utils/donation'

describe('donation', () => {
  it('reads amounts as people write them', () => {
    expect(['12', '12,5', '12,50', 'R$ 12', '1.000,00', '1000'].map(centsOf)).toEqual([1200, 1250, 1250, 1200, 100_000, 100_000])
    for (const t of ['', 'abc', '12.5', '-5', '1,234', '1e3', '12,']) expect(centsOf(t)).toBeNull()
  })
})

describe('the one being paid', () => {
  const store = new Map<string, string>()
  globalThis.sessionStorage = { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v), removeItem: (k: string) => void store.delete(k) } as Storage
  afterEach(() => store.clear())

  it('comes back after a reload, if it makes sense', () => {
    const d = { reference: 'abc', url: 'https://checkout.livepix.gg/abc', cents: 1000 }
    keepDonation(d)
    expect(keptDonation()).toEqual(d)
    keepDonation({ ...d, url: 'javascript:alert(1)' })
    expect(keptDonation()).toBeNull()
    keepDonation(null)
    expect(keptDonation()).toBeNull()
  })
})
