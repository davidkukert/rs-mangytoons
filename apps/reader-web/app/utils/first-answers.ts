/**
 * Prototype: answers that the web server put in the page, as seen by who isn't
 * signed in. Each one serves once, so what is asked again is always new.
 */
let answers: Record<string, unknown> | undefined

/** The name of the operation and its variables. */
export function answerKey(query: string, variables: Record<string, unknown> = {}): string {
  const known = Object.entries(variables).filter(([, v]) => v !== undefined).sort(([a], [b]) => (a < b ? -1 : 1))
  return `${/^\s*query (\w+)/.exec(query)?.[1]} ${JSON.stringify(Object.fromEntries(known))}`
}

export function takeFirstAnswer<T>(query: string, variables?: Record<string, unknown>): T | undefined {
  if (!answers) {
    try {
      answers = JSON.parse(document.getElementById('mt-first')?.textContent || '{}') as Record<string, unknown>
    }
    catch {
      answers = {}
    }
  }
  const key = answerKey(query, variables)
  const found = answers[key] as T | undefined
  answers[key] = undefined
  return found
}
