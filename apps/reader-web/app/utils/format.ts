// Re-exported so Nuxt auto-imports the shared helpers in components and pages.
export {
  WORK_TYPE_LABEL,
  WORK_STATUS_LABEL,
  LIBRARY_STATUS_LABEL,
  RATING_LABEL,
  DIRECTION_LABEL,
  SORT_LABEL,
  formatRating,
  relativeTime,
  formatDateTime,
  chapterLabel,
  errorMessage,
} from '#web-core/format'

/** "A", "A e B", "A, B e C". */
export function groupNames(groups: { name: string }[]): string {
  return new Intl.ListFormat('pt-BR', { type: 'conjunction' }).format(groups.map(g => g.name))
}
