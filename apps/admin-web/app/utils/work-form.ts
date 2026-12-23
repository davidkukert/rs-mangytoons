/** State of the work form: defaults, the API input and change tracking. */
import type { WorkFull } from '~/graphql/types'

export interface WorkFormState {
  title: string
  slug: string
  altTitles: string
  synopsis: string
  synopsisUntranslated: boolean
  shareTitle: string
  shareDescription: string
  showSchedule: boolean
  type: string
  status: string
  originalLanguage: string
  originCountry: string
  releaseYear: string
  contentRating: string
  readingDirection: string
  genreIds: string[]
  categoryIds: string[]
  tagIds: string[]
  authorIds: string[]
  artistIds: string[]
}

export function formFromWork(w?: WorkFull | null): WorkFormState {
  return {
    title: w?.title ?? '',
    slug: w?.slug ?? '',
    altTitles: w?.altTitles.join('\n') ?? '',
    synopsis: w?.synopsis ?? '',
    synopsisUntranslated: w?.synopsisUntranslated ?? false,
    shareTitle: w?.shareTitle ?? '',
    shareDescription: w?.shareDescription ?? '',
    showSchedule: w?.showSchedule ?? false,
    type: w?.type ?? 'MANGA',
    status: w?.status ?? 'ONGOING',
    originalLanguage: w?.originalLanguage ?? 'ja',
    originCountry: w?.originCountry ?? '',
    releaseYear: w?.releaseYear ? String(w.releaseYear) : '',
    contentRating: w?.contentRating ?? 'SAFE',
    readingDirection: w?.readingDirection ?? 'RTL',
    genreIds: w?.genres.map(g => g.id) ?? [],
    categoryIds: w?.categories.map(g => g.id) ?? [],
    tagIds: w?.tags.map(g => g.id) ?? [],
    authorIds: w?.authors.map(g => g.id) ?? [],
    artistIds: w?.artists.map(g => g.id) ?? [],
  }
}

/** Reading direction and language that usually go with a type (new works only). */
export function defaultsForType(type: string, language: string): { readingDirection: string, originalLanguage: string } {
  return {
    readingDirection: type === 'MANGA' ? 'RTL' : type === 'MANHWA' || type === 'WEBTOON' ? 'VERTICAL' : 'LTR',
    originalLanguage: type === 'MANHWA' ? 'ko' : type === 'MANHUA' ? 'zh' : type === 'MANGA' ? 'ja' : language,
  }
}

export function inputFromForm(f: WorkFormState): Record<string, unknown> {
  const year = f.releaseYear.trim()
  return {
    title: f.title.trim(),
    slug: f.slug.trim() || undefined,
    altTitles: f.altTitles.split('\n').map(s => s.trim()).filter(Boolean),
    synopsis: f.synopsis,
    synopsisUntranslated: f.synopsisUntranslated && !!f.synopsis.trim(),
    shareTitle: f.shareTitle.trim(),
    shareDescription: f.shareDescription.trim(),
    showSchedule: f.showSchedule,
    type: f.type,
    status: f.status,
    originalLanguage: f.originalLanguage.trim(),
    originCountry: f.originCountry.trim() || null,
    releaseYear: year ? Number(year) : null,
    contentRating: f.contentRating,
    readingDirection: f.readingDirection,
    genreIds: f.genreIds,
    categoryIds: f.categoryIds,
    tagIds: f.tagIds,
    authorIds: f.authorIds,
    artistIds: f.artistIds,
  }
}

/** Whether the form differs from what was loaded (whitespace-only edits don't count). */
export function formChanged(a: WorkFormState, b: WorkFormState): boolean {
  return JSON.stringify(inputFromForm(a)) !== JSON.stringify(inputFromForm(b))
}

/** Sections of the form, in order (anchors of the side navigation). */
export const WORK_SECTIONS = [
  { id: 'informacoes', label: 'Informações' },
  { id: 'classificacao', label: 'Classificação' },
  { id: 'creditos', label: 'Créditos' },
  { id: 'capa', label: 'Capa' },
  { id: 'link', label: 'Link' },
] as const

/** Covers are shown at 2:3; tell the editor when an image will be cropped noticeably. */
export function coverCrop(width: number, height: number): 'ok' | 'wide' | 'tall' {
  if (!width || !height) return 'ok'
  const ratio = width / height
  if (Math.abs(ratio - 2 / 3) <= 0.04) return 'ok'
  return ratio > 2 / 3 ? 'wide' : 'tall'
}

export const MAX_SHARE_DESCRIPTION = 200
/** How the link of the work looks, by the same rules as the API (Work::shared_description). */
export function sharedLink(f: Pick<WorkFormState, 'title' | 'synopsis' | 'synopsisUntranslated' | 'contentRating' | 'shareTitle' | 'shareDescription'>): { title: string, description: string, cover: boolean } {
  const line = (t: string) => t.trim().replace(/\s+/g, ' ')
  const title = line(f.title) || 'Título da obra'
  if (f.contentRating === 'MATURE') return { title, description: 'Obra para maiores de 18 anos.', cover: false }
  let text = line(f.shareDescription) || (f.synopsisUntranslated ? '' : line(f.synopsis))
  if ([...text].length > MAX_SHARE_DESCRIPTION) {
    const cut = [...text].slice(0, MAX_SHARE_DESCRIPTION - 1).join('')
    text = `${cut.slice(0, cut.lastIndexOf(' ') > 0 ? cut.lastIndexOf(' ') : undefined).replace(/[,;: ]+$/, '')}…`
  }
  return { title: line(f.shareTitle) || title, description: text || `Leia ${title} no Mangytoons.`, cover: true }
}
