import { describe, expect, it } from 'vitest'
import { money, parseMoney } from '../../app/utils/billing'

describe('prices', () => {
  it('reads what people type', () => {
    expect(parseMoney('9,90')).toBe(990)
    expect(parseMoney('9.9')).toBe(990)
    expect(parseMoney('R$ 1.234,05')).toBe(123405)
    expect(parseMoney('1.234')).toBe(123400)
    expect(parseMoney('10')).toBe(1000)
    for (const bad of ['', 'dez', '-1', '9,999', '1,2,3']) expect(parseMoney(bad)).toBeNull()
  })
  it('shows reais', () => {
    expect(money(123405).replace(/\s/g, ' ')).toBe('R$ 1.234,05')
  })
})
