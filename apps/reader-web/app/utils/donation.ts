/** What a person may give, in cents: the API checks the same. */
export const DONATION_MIN = 100
export const DONATION_MAX = 100_000
export const DONATION_OPTIONS = [500, 1000, 2000, 5000]

/** `12`, `12,5` or `R$ 1.000,00` in cents (null: not an amount). */
export function centsOf(text: string): number | null {
  const m = /^(?:R\$)?\s*(\d{1,3}(?:\.\d{3})+|\d+)(?:,(\d{1,2}))?$/.exec(text.trim())
  if (!m) return null
  return Number(m[1]!.replaceAll('.', '')) * 100 + Number((m[2] ?? '').padEnd(2, '0'))
}

/** A donation waiting for the payment, kept while this tab is open. */
export interface PendingDonation { reference: string, url: string, cents: number }
const KEY = 'mt.doacao'

export function keepDonation(d: PendingDonation | null) {
  try {
    if (d) sessionStorage.setItem(KEY, JSON.stringify(d))
    else sessionStorage.removeItem(KEY)
  }
  catch { /* storage blocked: only lost if the page is reloaded */ }
}

export function keptDonation(): PendingDonation | null {
  try {
    const d = JSON.parse(sessionStorage.getItem(KEY) ?? 'null') as PendingDonation | null
    return d && typeof d.reference === 'string' && /^https?:\/\//.test(d.url) && typeof d.cents === 'number' ? d : null
  }
  catch {
    return null
  }
}
