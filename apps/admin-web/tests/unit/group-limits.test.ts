import { describe, expect, it } from 'vitest'
import { megabytes } from '../../app/utils/groups'

describe('megabytes', () => {
  it('shows what people read', () => {
    expect(megabytes(850)).toBe('850 MB')
    expect(megabytes(5120)).toBe('5 GB')
    expect(megabytes(1229)).toBe('1,2 GB')
  })
})
