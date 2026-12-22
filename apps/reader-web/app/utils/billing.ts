import type { Order, Plan } from '~/graphql/types'

const reais = new Intl.NumberFormat('pt-BR', { style: 'currency', currency: 'BRL' })
/** 990 → R$ 9,90 */
export const money = (cents: number) => reais.format(cents / 100)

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

export const longDate = (iso: string) => new Date(iso).toLocaleDateString('pt-BR', { day: 'numeric', month: 'long', year: 'numeric' })
