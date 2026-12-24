/** The chapters of a request, as the person wrote them. */
export function claimedChapters(text: string): string {
  return /^[\d.]+$/.test(text) ? `Capítulo ${text}` : `Capítulos ${text}`
}
