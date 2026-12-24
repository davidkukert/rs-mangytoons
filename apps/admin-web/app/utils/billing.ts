const reais = new Intl.NumberFormat('pt-BR', { style: 'currency', currency: 'BRL' })
/** 990 → R$ 9,90 */
export const money = (cents: number) => reais.format(cents / 100)

/** 1 → 1 moeda */
export const coins = (n: number) => `${n.toLocaleString('pt-BR')} ${Math.abs(n) === 1 ? 'moeda' : 'moedas'}`

/** "9,90", "R$ 1.234,5" → cents; null: not a price */
export function parseMoney(text: string): number | null {
  const t = text.replace(/^\s*R\$/, '').trim()
  const m = /^(\d{1,3}(?:\.\d{3})+|\d+)(?:[.,](\d{1,2}))?$/.exec(t)
  if (!m) return null
  return Number(m[1]!.replaceAll('.', '')) * 100 + Number((m[2] ?? '').padEnd(2, '0'))
}
