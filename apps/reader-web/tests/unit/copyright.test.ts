import { describe, expect, it } from 'vitest'
import { workSlug } from '../../app/utils/copyright'

describe('the work of a request', () => {
  it('is read from its address', () => {
    expect(workSlug(' https://mangytoons.app/obras/Minha-Obra?x=1#capitulos ')).toBe('minha-obra')
    expect(workSlug('/obras/minha-obra')).toBe('minha-obra')
    expect(workSlug('minha-obra')).toBe('minha-obra')
  })
  it('is not just any text', () => {
    for (const t of ['', 'Minha obra', 'https://mangytoons.app/ler/123']) expect(workSlug(t)).toBeNull()
  })
})
