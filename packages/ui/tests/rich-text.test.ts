import { describe, expect, it } from 'vitest'
import { parseRichText, richInline, safeHref, textParts } from '../app/utils/rich-text'

describe('rich text', () => {
  it('reads titles, paragraphs, lists and the contact', () => {
    expect(parseRichText('Oi\ntudo bem?\n\n## Convivência\n- um\n- dois\n1. três\n\n{contato}\n### Convivência')).toEqual([
      { kind: 'p', lines: [['Oi'], ['tudo bem?']] },
      { kind: 'h2', id: 'convivencia', text: ['Convivência'] },
      { kind: 'ul', items: [['um'], ['dois']] },
      { kind: 'ol', items: [['três']] },
      { kind: 'contact' },
      { kind: 'h3', id: 'convivencia-2', text: ['Convivência'] },
    ])
  })

  it('leaves out what is off', () => {
    const t = '- a\n{vendas}\n- b\n{fim}\n- c\n{doacoes}\n## D\n{fim}\n\nfim'
    expect(textParts(t, { vendas: false, doacoes: false })).toBe('- a\n- c\n\nfim')
    expect(textParts(t, { vendas: true, doacoes: true })).toBe('- a\n- b\n- c\n## D\n\nfim')
    // without the end: until the next mark, or the end of the text
    expect(textParts('a\n{vendas}\nb\n{doacoes}\nc', { vendas: false, doacoes: true })).toBe('a\nc')
  })

  it('does not take the ids of the layout', () => {
    expect(parseRichText('## Conteúdo')).toEqual([{ kind: 'h2', id: 'conteudo-2', text: ['Conteúdo'] }])
  })

  it('reads bold and links, one inside the other', () => {
    expect(richInline('a **b [c](/d)** [e](https://f.g) h')).toEqual([
      'a ', { bold: ['b ', { href: '/d', text: ['c'] }] }, ' ', { href: 'https://f.g', text: ['e'] }, ' h',
    ])
  })

  it('leaves everything else as text', () => {
    for (const t of ['[x](javascript:alert)', '[x](//evil.example)', '[x](/\\evil.example)', '<b>oi</b>', '2 ** 3', '#sem-espaço']) {
      expect(richInline(t)).toEqual([t])
    }
    expect(safeHref('mailto:a@b.c')).toBe(true)
    expect(safeHref('data:text/html,x')).toBe(false)
  })
})
