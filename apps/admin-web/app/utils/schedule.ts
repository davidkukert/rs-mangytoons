/** Conversions between API instants (UTC) and `<input type="datetime-local">` (browser time zone). */

const pad = (n: number, size = 2) => String(n).padStart(size, '0')

/** `YYYY-MM-DDTHH:mm` in the browser's time zone. */
export function toLocalInput(d: Date): string {
  return `${pad(d.getFullYear(), 4)}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`
}

/** The instant typed in the input, or null when incomplete or invalid. */
export function fromLocalInput(value: string): Date | null {
  if (!/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}/.test(value)) return null
  const d = new Date(value) // no offset: read as local time
  return Number.isNaN(d.getTime()) ? null : d
}

/** First suggestion: the next full hour, at least one hour from now. */
export function defaultSchedule(now = new Date()): Date {
  const d = new Date(now)
  d.setHours(d.getHours() + (d.getMinutes() ? 2 : 1), 0, 0, 0)
  return d
}

/** What is wrong with the typed time, if anything. */
export function scheduleProblem(value: string, now = new Date()): string | null {
  const d = fromLocalInput(value)
  if (!d) return 'Informe a data e a hora.'
  if (d <= now) return 'Escolha uma data e hora no futuro.'
  return null
}

/** "America/Sao_Paulo (GMT-3)" */
export function timeZoneLabel(d = new Date()): string {
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone
  const offset = new Intl.DateTimeFormat('pt-BR', { timeZoneName: 'shortOffset' }).formatToParts(d).find(p => p.type === 'timeZoneName')?.value
  return offset && offset !== zone ? `${zone} (${offset})` : zone
}
