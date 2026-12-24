import { describe, expect, it } from 'vitest'
import { chaptersBetween, linkProblem } from '../../app/utils/groups'

describe('groups', () => {
  it('only takes complete https addresses', () => {
    expect(linkProblem('')).toBe('')
    expect(linkProblem(' https://discord.gg/lua ')).toBe('')
    for (const bad of ['discord.gg/lua', 'http://site.com', 'javascript:alert(1)', 'https://a@b.com', 'https://localhost', 'https://a.com:8080'])
      expect(linkProblem(bad), bad).not.toBe('')
  })

  it('finds the chapters of a range', () => {
    const list = [1, 2, 2.5, 3, 10].map(number => ({ number }))
    const pick = (a: string, b: string) => chaptersBetween(list, a, b).map(c => c.number)
    expect(pick('2', '')).toEqual([2])
    expect(pick('2', '3')).toEqual([2, 2.5, 3])
    expect(pick('3', '2,5')).toEqual([2.5, 3])
    expect(pick('', '3')).toEqual([])
    expect(pick('x', '3')).toEqual([])
  })
})
