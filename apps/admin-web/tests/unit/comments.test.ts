import { describe, expect, it } from 'vitest'
import { highlight } from '../../app/utils/comments'

const show = (text: string, words: string[]) => highlight(text, words).map(p => (p.hit ? `[${p.text}]` : p.text)).join('')

describe('banned words in a comment', () => {
  it('marks whole words whatever the case and accents', () => {
    expect(show('Que PANTANO, pântano! Pantanoso.', ['Pântano'])).toBe('Que [PANTANO], [pântano]! Pantanoso.')
    expect(show('pa\u0302ntano', ['pântano'])).toBe('[pa\u0302ntano]')
  })
  it('marks expressions across punctuation and joins overlaps', () => {
    expect(show('Vai,\nembora logo', ['vai embora'])).toBe('[Vai,\nembora] logo')
    expect(show('vai embora logo', ['vai embora', 'embora logo'])).toBe('[vai embora][ logo]')
  })
  it('keeps the text whole without words', () => {
    expect(highlight('oi', [])).toEqual([{ text: 'oi', hit: false }])
    expect(highlight('', ['oi'])).toEqual([])
  })
})
