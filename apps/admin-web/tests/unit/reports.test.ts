import { describe, expect, it } from 'vitest'
import { problems, type Report } from '../../app/utils/reports'

const report = (id: string, kind: string, pageNumber: number | null, details = ''): Report => ({ id, kind, pageNumber, details, createdAt: '2026-12-22T12:00:00Z', closedAt: null })

describe('reported problems', () => {
  it('joins what several readers say about the same page', () => {
    const list = problems([
      report('1', 'WRONG_ORDER', null),
      report('2', 'MISSING_PAGE', 4, 'pula da 3 para a 5'),
      report('3', 'MISSING_PAGE', 4),
      report('4', 'MISSING_PAGE', 5),
    ])
    expect(list.map(p => [p.label, p.count])).toEqual([
      ['Fora de ordem, capítulo todo', 1],
      ['Página faltando, página 4', 2],
      ['Página faltando, página 5', 1],
    ])
    expect(list[1]!.notes.map(n => n.text)).toEqual(['pula da 3 para a 5'])
  })
})
