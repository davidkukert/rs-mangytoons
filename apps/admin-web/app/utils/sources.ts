/** Public catalogs that fill in a new work. */
import { DIRECTION_LABEL, RATING_LABEL, WORK_STATUS_LABEL, WORK_TYPE_LABEL } from './format'
import type { WorkFormState } from './work-form'

export type SourceKey = 'ANILIST' | 'MANGAUPDATES'
export type SourceProblem = 'UNAVAILABLE' | 'BUSY' | 'NOT_FOUND' | 'REFUSED' | 'TURNED_OFF'
export interface SourceSetting { source: SourceKey, enabled: boolean }
export interface SourceHit { externalId: string, title: string, type: string, releaseYear: number | null, status: string | null }
export interface SourceMatch { name: string, id: string | null }
export interface SourceLookalike { id: string, title: string, isSame: boolean, isDeleted: boolean }
export interface SourceWork {
  externalId: string
  url: string
  title: string
  altTitles: string[]
  synopsis: string
  type: string
  status: string | null
  originalLanguage: string | null
  originCountry: string | null
  releaseYear: number | null
  contentRating: string
  readingDirection: string
  genres: SourceMatch[]
  categories: SourceMatch[]
  tags: SourceMatch[]
  authors: SourceMatch[]
  artists: SourceMatch[]
  hasCover: boolean
  lookalikes: SourceLookalike[]
}

/** The lists of names, and what they are called. */
export const SOURCE_LISTS = [
  { key: 'genres', ids: 'genreIds', label: 'Gêneros' },
  { key: 'categories', ids: 'categoryIds', label: 'Categorias' },
  { key: 'tags', ids: 'tagIds', label: 'Tags' },
  { key: 'authors', ids: 'authorIds', label: 'Autoria' },
  { key: 'artists', ids: 'artistIds', label: 'Arte' },
] as const
export type SourceList = typeof SOURCE_LISTS[number]['key']

/** What the person decided to bring. */
export interface SourceChoice {
  source: SourceKey
  work: SourceWork
  /** names to create here, by list */
  create: Record<SourceList, string[]>
  cover: File | null
  /** in an existing work: only these fields */
  fields: DifferenceKey[] | null
}

/** A page of a work in a source. */
export interface SourceLink { source: SourceKey, externalId: string, url: string }

export const SOURCE_INFO: Record<SourceKey, { name: string, site: string, terms: string, rules: string[] }> = {
  ANILIST: {
    name: 'AniList',
    site: 'https://anilist.co',
    terms: 'https://docs.anilist.co/guide/terms-of-use',
    rules: [
      'Grátis para serviços que faturam menos de US$ 150 por mês; acima disso, exige licença.',
      'Proíbe serviços concorrentes de listas e acompanhamento. Como este site tem biblioteca e listas, escreva para contact@anilist.co antes de usar.',
      'Proíbe copiar a base em massa.',
    ],
  },
  MANGAUPDATES: {
    name: 'MangaUpdates',
    site: 'https://www.mangaupdates.com',
    terms: 'https://api.mangaupdates.com/',
    rules: [
      'Desencoraja o uso comercial, mas não o proíbe.',
      'Exige crédito com link para a página da obra.',
      'Proíbe copiar a base em massa.',
    ],
  },
}

export function sourceProblem(problem: SourceProblem, source: SourceKey): string {
  const name = SOURCE_INFO[source].name
  switch (problem) {
    case 'UNAVAILABLE': return `${name} não respondeu. Tente de novo em instantes ou use outra fonte.`
    case 'BUSY': return `Muitas buscas seguidas em ${name}. Aguarde um minuto ou use outra fonte.`
    case 'NOT_FOUND': return `${name} não tem essa obra, ou ela não é um quadrinho.`
    case 'REFUSED': return 'Esta obra não pode ser importada: a fonte indica conteúdo sexual com menores de idade.'
    case 'TURNED_OFF': return `${name} está desligada em “Fontes de dados”.`
  }
}

/** Names that don't exist here, without repeating someone who writes and draws. */
export function missingNames(work: SourceWork): { key: SourceList, label: string, names: string[] }[] {
  return SOURCE_LISTS
    .map(l => ({ key: l.key, label: l.label, names: work[l.key].filter(m => !m.id).map(m => m.name) }))
    .filter(l => l.names.length)
}

/** The form with what came. Ids of what was created are added later. */
export function formFromSource(work: SourceWork, form: WorkFormState): Partial<WorkFormState> {
  const ids = (l: SourceMatch[]) => [...new Set(l.flatMap(m => (m.id ? [m.id] : [])))]
  return {
    title: work.title,
    altTitles: work.altTitles.join('\n'),
    synopsis: work.synopsis,
    synopsisUntranslated: !!work.synopsis,
    status: work.status ?? form.status,
    originalLanguage: work.originalLanguage ?? form.originalLanguage,
    originCountry: work.originCountry ?? '',
    releaseYear: work.releaseYear ? String(work.releaseYear) : '',
    contentRating: work.contentRating,
    readingDirection: work.readingDirection,
    genreIds: ids(work.genres),
    categoryIds: ids(work.categories),
    tagIds: ids(work.tags),
    authorIds: ids(work.authors),
    artistIds: ids(work.artists),
  }
}

const SCALARS = {
  title: { label: 'Título' },
  synopsis: { label: 'Sinopse' },
  type: { label: 'Tipo', names: WORK_TYPE_LABEL },
  status: { label: 'Situação', names: WORK_STATUS_LABEL },
  readingDirection: { label: 'Direção de leitura', names: DIRECTION_LABEL },
  contentRating: { label: 'Classificação indicativa', names: RATING_LABEL },
  originalLanguage: { label: 'Idioma original' },
  originCountry: { label: 'País de origem' },
  releaseYear: { label: 'Ano de lançamento' },
} as const satisfies Partial<Record<keyof WorkFormState, { label: string, names?: Record<string, string> }>>
type ScalarKey = keyof typeof SCALARS
export type DifferenceKey = ScalarKey | 'altTitles' | SourceList

/** Something the source says and the form doesn't. Lists only grow. */
export interface Difference { key: DifferenceKey, label: string, current: string, next: string, adds: boolean }

const titlesOf = (text: string) => text.split('\n').map(s => s.trim()).filter(Boolean)
const MAX_TITLES = 20

function newTitles(work: SourceWork, form: WorkFormState): string[] {
  const known = new Set([form.title.trim(), ...titlesOf(form.altTitles)].map(s => s.toLowerCase()))
  return [work.title, ...work.altTitles]
    .filter(t => !known.has(t.toLowerCase()))
    .slice(0, Math.max(0, MAX_TITLES - titlesOf(form.altTitles).length))
}

export function differences(work: SourceWork, form: WorkFormState): Difference[] {
  const out: Difference[] = []
  for (const key of Object.keys(SCALARS) as ScalarKey[]) {
    const next = String(work[key] ?? '').trim()
    const current = form[key].trim()
    if (!next || next === current) continue
    const { label, names } = SCALARS[key] as { label: string, names?: Record<string, string> }
    out.push({ key, label, current: names?.[current] ?? current, next: names?.[next] ?? next, adds: false })
  }
  const titles = newTitles(work, form)
  if (titles.length) out.splice(1, 0, { key: 'altTitles', label: 'Títulos alternativos', current: '', next: titles.join(', '), adds: true })
  for (const l of SOURCE_LISTS) {
    const names = new Map(work[l.key].filter(m => m.id && !form[l.ids].includes(m.id)).map(m => [m.id, m.name]))
    if (names.size) out.push({ key: l.key, label: l.label, current: '', next: [...names.values()].join(', '), adds: true })
  }
  return out
}

/** Only the chosen fields change; lists keep what they had. */
export function applyDifferences(work: SourceWork, form: WorkFormState, keys: DifferenceKey[]): Partial<WorkFormState> {
  const all = formFromSource(work, form)
  const out: Partial<WorkFormState> = {}
  for (const key of keys) {
    const list = SOURCE_LISTS.find(l => l.key === key)
    if (list) out[list.ids] = [...new Set([...form[list.ids], ...all[list.ids]!])]
    else if (key === 'altTitles') out.altTitles = [...titlesOf(form.altTitles), ...newTitles(work, form)].join('\n')
    else {
      out[key as ScalarKey] = all[key as ScalarKey] ?? work.type
      if (key === 'synopsis') out.synopsisUntranslated = true
    }
  }
  return out
}

/** The cover as a file, to go with the form like one picked by hand. */
export function fileFromBase64(base64: string, type: string): File {
  const bytes = Uint8Array.from(atob(base64), c => c.charCodeAt(0))
  return new File([bytes], `capa.${type.split('/')[1]?.replace('jpeg', 'jpg') ?? 'img'}`, { type })
}
