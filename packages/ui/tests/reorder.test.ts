import { describe, expect, it } from 'vitest'
import { moveItem } from '../app/utils/reorder'

describe('moveItem', () => {
  it('moves within the list and ignores unknown positions', () => {
    expect(moveItem(['a', 'b', 'c'], 0, 2)).toEqual(['b', 'c', 'a'])
    expect(moveItem(['a', 'b', 'c'], 2, -5)).toEqual(['c', 'a', 'b'])
    expect(moveItem(['a'], 3, 0)).toEqual(['a'])
  })
})
