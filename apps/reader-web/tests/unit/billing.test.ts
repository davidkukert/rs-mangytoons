import { describe, expect, it } from 'vitest'
import { coins, days, entryLabel, money, monthly } from '../../app/utils/billing'

describe('billing', () => {
  it('shows prices in reais', () => {
    expect(money(990).replace(/\s/g, ' ')).toBe('R$ 9,90')
    expect(days(1)).toBe('1 dia')
    expect(days(30)).toBe('30 dias')
  })
  it('tells what happened to the coins', () => {
    expect(coins(1)).toBe('1 moeda')
    expect(coins(-1200)).toBe('-1.200 moedas')
    const e = { id: 'x', kind: 'UNLOCK' as const, coins: -4, note: '', createdAt: '', item: null, displayNumber: '12.5', workTitle: 'Obra' }
    expect(entryLabel(e)).toBe('Liberou Obra · Capítulo 12.5')
    expect(entryLabel({ ...e, workTitle: null })).toBe('Liberou capítulo que não existe mais')
    expect(entryLabel({ ...e, kind: 'COURTESY', note: 'Desculpas' })).toBe('Presente do site: Desculpas')
  })
  it('compares long plans by 30 days', () => {
    const plan = { id: 'x', name: 'x', days: 360, priceCents: 9600, isActive: true }
    expect(monthly(plan)?.replace(/\s/g, ' ')).toBe('R$ 8,00 a cada 30 dias')
    expect(monthly({ ...plan, days: 30 })).toBeNull()
  })
})
