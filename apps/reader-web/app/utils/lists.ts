/** What went wrong with a list, naming the limits. */
export function listError(e: unknown): string {
  const text = e instanceof Error ? e.message : ''
  if (/at most \d+ lists/.test(text)) return 'Você já tem 50 listas, que é o limite. Exclua uma para criar outra.'
  if (/at most \d+ works/.test(text)) return 'Esta lista já tem 200 obras, que é o limite.'
  return errorMessage(e)
}

export const workCountLabel = (n: number) => (n === 1 ? '1 obra' : `${n} obras`)
