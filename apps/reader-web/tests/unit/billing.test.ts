import { describe, expect, it } from 'vitest'
import { days, money, monthly } from '../../app/utils/billing'

describe('billing', () => {
  it('shows prices in reais', () => {
    expect(money(990).replace(/\s/g, ' ')).toBe('R$ 9,90')
    expect(days(1)).toBe('1 dia')
    expect(days(30)).toBe('30 dias')
  })
  it('compares long plans by 30 days', () => {
    const plan = { id: 'x', name: 'x', days: 360, priceCents: 9600, isActive: true }
    expect(monthly(plan)?.replace(/\s/g, ' ')).toBe('R$ 8,00 a cada 30 dias')
    expect(monthly({ ...plan, days: 30 })).toBeNull()
  })
})
