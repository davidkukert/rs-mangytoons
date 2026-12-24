import type { CoinEntry, Order, Plan } from '~/graphql/types'

const reais = new Intl.NumberFormat('pt-BR', { style: 'currency', currency: 'BRL' })
/** 990 → R$ 9,90 */
export const money = (cents: number) => reais.format(cents / 100)

/** 1 → 1 moeda */
export const coins = (n: number) => `${n.toLocaleString('pt-BR')} ${Math.abs(n) === 1 ? 'moeda' : 'moedas'}`

export const days = (n: number) => (n === 1 ? '1 dia' : `${n} dias`)

/** What 30 days cost in the plan, to compare plans (null: it is about that long). */
export function monthly(p: Plan): string | null {
  return p.days < 45 ? null : `${money(Math.round(p.priceCents * 30 / p.days))} a cada 30 dias`
}

export const ORDER_STATUS: Record<Order['status'], string> = {
  OPEN: 'Aguardando pagamento',
  PAID: 'Pago',
  EXPIRED: 'Vencido',
  REFUNDING: 'Devolução a caminho',
  REFUNDED: 'Devolvido',
}

/** What a line of the statement of coins is about. */
export function entryLabel(e: CoinEntry): string {
  const chapter = e.workTitle ? `${e.workTitle} · Capítulo ${e.displayNumber}` : 'capítulo que não existe mais'
  switch (e.kind) {
    case 'PURCHASE': return `Compra: ${e.item}`
    case 'REFUND': return `Compra devolvida: ${e.item}`
    case 'UNLOCK': return `Liberou ${chapter}`
    case 'UNLOCK_RETURNED': return `Moedas de volta: ${chapter}`
    case 'COURTESY': return `Presente do site${e.note ? `: ${e.note}` : ''}`
    case 'CORRECTION': return `Correção do site${e.note ? `: ${e.note}` : ''}`
  }
}

export const longDate = (iso: string) => new Date(iso).toLocaleDateString('pt-BR', { day: 'numeric', month: 'long', year: 'numeric' })
