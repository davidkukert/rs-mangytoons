// Re-exported so Nuxt auto-imports the shared helpers in components and pages.
export {
  WORK_TYPE_LABEL,
  WORK_STATUS_LABEL,
  RATING_LABEL,
  DIRECTION_LABEL,
  MIN_RATINGS,
  formatRating,
  relativeTime,
  chapterLabel,
  errorMessage,
} from '#web-core/format'

export const PUBLICATION_LABEL: Record<string, string> = { DRAFT: 'Rascunho', PUBLISHED: 'Publicada', ARCHIVED: 'Arquivada' }
export const CHAPTER_STATUS_LABEL: Record<string, string> = { DRAFT: 'Rascunho', PUBLISHED: 'Publicado' }
export const USER_STATUS_LABEL: Record<string, string> = { ACTIVE: 'Ativa', SUSPENDED: 'Suspensa', BANNED: 'Banida' }
export const TAXONOMY_LABEL: Record<string, string> = { GENRE: 'Gêneros', CATEGORY: 'Categorias', TAG: 'Tags' }

export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`
  const units = ['KB', 'MB', 'GB', 'TB']
  let v = n / 1024
  let i = 0
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024
    i++
  }
  return `${v.toFixed(v < 10 ? 1 : 0)} ${units[i]}`
}

export function formatDateTime(iso: string | null | undefined): string {
  if (!iso) return '—'
  return new Intl.DateTimeFormat('pt-BR', { dateStyle: 'short', timeStyle: 'short' }).format(new Date(iso))
}
