/** Ads sold by the site itself. */
import { fromLocalInput, toLocalInput } from './schedule'
import { toCsv } from './csv'

export type AdPosition = 'HOME' | 'CATALOG' | 'WORK' | 'CHAPTER_END'
export const AD_POSITIONS: Record<AdPosition, string> = {
  HOME: 'Início', CATALOG: 'Catálogo', WORK: 'Página da obra', CHAPTER_END: 'Fim do capítulo',
}
export const AD_CATEGORIES = {
  BOOKS: 'Livros e quadrinhos', GAMES: 'Jogos (sem apostas)', EVENTS: 'Eventos', EDUCATION: 'Educação', TECHNOLOGY: 'Tecnologia',
  FASHION: 'Moda', FOOD: 'Alimentação (sem bebidas alcoólicas)', SERVICES: 'Serviços', CAUSES: 'Causas e ONGs', OTHER: 'Outros',
}
export type AdCategory = keyof typeof AD_CATEGORIES

export interface AdImage { url: string, width: number, height: number }
export interface AdRow {
  id: string
  advertiser: string
  category: AdCategory
  altText: string
  linkUrl: string
  positions: AdPosition[]
  genreIds: string[]
  weight: number
  isPaused: boolean
  startsAt: string
  endsAt: string | null
  image: AdImage | null
  mobileImage: AdImage | null
  /** since it was created */
  views: number
  clicks: number
}

export type AdState = 'active' | 'paused' | 'scheduled' | 'ended'
export const AD_STATE: Record<AdState, { label: string, tone: 'ok' | 'neutral' | 'accent' }> = {
  active: { label: 'No ar', tone: 'ok' },
  paused: { label: 'Pausado', tone: 'neutral' },
  scheduled: { label: 'Agendado', tone: 'accent' },
  ended: { label: 'Encerrado', tone: 'neutral' },
}
export function adState(a: Pick<AdRow, 'isPaused' | 'startsAt' | 'endsAt'>, now = Date.now()): AdState {
  if (a.endsAt && Date.parse(a.endsAt) <= now) return 'ended'
  if (a.isPaused) return 'paused'
  return Date.parse(a.startsAt) > now ? 'scheduled' : 'active'
}

export interface AdForm {
  advertiser: string
  category: AdCategory | ''
  confirmsAllowed: boolean
  altText: string
  linkUrl: string
  positions: AdPosition[]
  genreIds: string[]
  weight: string
  /** `datetime-local` values; empty: now / until paused */
  startsAt: string
  endsAt: string
}

export function formFromAd(a: AdRow | null): AdForm {
  return {
    advertiser: a?.advertiser ?? '',
    category: a?.category ?? '',
    // said again on every change
    confirmsAllowed: false,
    altText: a?.altText ?? '',
    linkUrl: a?.linkUrl ?? '',
    positions: [...(a?.positions ?? [])],
    genreIds: [...(a?.genreIds ?? [])],
    weight: String(a?.weight ?? 1),
    startsAt: a ? toLocalInput(new Date(a.startsAt)) : '',
    endsAt: a?.endsAt ? toLocalInput(new Date(a.endsAt)) : '',
  }
}

export type AdErrors = Partial<Record<keyof AdForm | 'image' | 'mobileImage', string>>

/** The same rules as the API, checked before sending. */
export function adErrors(f: AdForm, hasImage: boolean, now = new Date()): AdErrors {
  const out: AdErrors = {}
  if (!f.advertiser.trim()) out.advertiser = 'Informe o anunciante.'
  if (!f.category) out.category = 'Escolha a categoria.'
  if (!f.confirmsAllowed) out.confirmsAllowed = 'Confirme para salvar.'
  if (!f.altText.trim()) out.altText = 'Descreva o que o anúncio diz.'
  const url = f.linkUrl.trim()
  if (!/^\/(?![/\\])\S*$/.test(url) && !/^https:\/\/[\p{L}\p{N}]\S*$/u.test(url)) out.linkUrl = 'Use um endereço que comece com https://, ou do próprio site (/catalogo).'
  if (!f.positions.length) out.positions = 'Escolha ao menos um lugar.'
  if (f.genreIds.length > 20) out.genreIds = 'No máximo 20 gêneros.'
  if (!hasImage) out.image = 'Escolha a imagem.'
  const start = f.startsAt ? fromLocalInput(f.startsAt) : now
  const end = f.endsAt ? fromLocalInput(f.endsAt) : null
  if (!start) out.startsAt = 'Informe a data e a hora completas.'
  if (f.endsAt && !end) out.endsAt = 'Informe a data e a hora completas.'
  if (start && end && end <= start) out.endsAt = 'O fim precisa ser depois do início.'
  return out
}

export const AD_ACCEPT = 'image/jpeg,image/png,image/webp'
export const MAX_AD_BYTES = 500 * 1024
/** What is wrong with the file, if anything. The API also refuses what moves. */
export function adImageProblem(mobile: boolean, f: { type: string, size: number }, w: number, h: number): string | null {
  if (!AD_ACCEPT.split(',').includes(f.type)) return 'Use uma imagem JPEG, PNG ou WebP.'
  if (f.size > MAX_AD_BYTES) return `A imagem tem ${Math.ceil(f.size / 1024)} KB; o máximo é 500 KB.`
  const ok = mobile ? w >= 300 && w >= h : w >= 600 && w >= h * 2
  if (ok && w <= h * 10) return null
  return `A imagem tem ${w} × ${h} px. ${mobile ? 'Use ao menos 300 px de largura, de quadrada a 10 vezes mais larga que alta.' : 'Use ao menos 600 px de largura, de 2 a 10 vezes mais larga que alta.'}`
}

/** Sums of a place in a day of Brasília. */
export interface AdDay { day: string, position: AdPosition, views: number, clicks: number }
type Sums = Pick<AdDay, 'views' | 'clicks'>

export function sumOf(list: Sums[]): Sums {
  return list.reduce((a, d) => ({ views: a.views + d.views, clicks: a.clicks + d.clicks }), { views: 0, clicks: 0 })
}
export const byDay = (list: AdDay[]) => [...new Set(list.map(d => d.day))].map(day => ({ day, ...sumOf(list.filter(d => d.day === day)) }))
export const byPosition = (list: AdDay[]) => (Object.keys(AD_POSITIONS) as AdPosition[])
  .map(position => ({ position, ...sumOf(list.filter(d => d.position === position)) }))
  .filter(r => r.views || r.clicks)

export function clickRate(s: Sums): string {
  return s.views ? (s.clicks / s.views).toLocaleString('pt-BR', { style: 'percent', maximumFractionDigits: 2 }) : '—'
}

export const adDaysCsv = (list: AdDay[]) =>
  toCsv(['Dia', 'Lugar', 'Exibições', 'Cliques'], list.map(d => [d.day, AD_POSITIONS[d.position], d.views, d.clicks]))

export const AD_SOURCES = { OWN: 'Só próprios', OWN_FIRST: 'Próprios primeiro, e a rede quando não houver', NETWORK: 'Só a rede' }
export interface AdNetwork {
  enabled: boolean
  client: string | null
  places: { position: AdPosition, source: keyof typeof AD_SOURCES, slot: string | null }[]
}
export function networkErrors(n: AdNetwork): { client?: string, places: Partial<Record<AdPosition, string>> } {
  const client = n.client?.trim() ?? ''
  const out: ReturnType<typeof networkErrors> = { places: {} }
  if (client ? !/^ca-pub-\d{16}$/.test(client) : n.enabled) out.client = 'Use ca-pub- e 16 números, como aparece no AdSense.'
  for (const p of n.places) {
    const slot = p.slot?.trim() ?? ''
    if (slot ? !/^\d{6,20}$/.test(slot) : p.source !== 'OWN') out.places[p.position] = 'Informe o número do bloco, só com dígitos.'
  }
  return out
}

export interface Adsterra {
  site: boolean
  app: boolean
  places: { position: AdPosition, source: keyof typeof AD_SOURCES, phoneKey: string | null, phoneTall: boolean, wideKey: string | null }[]
}
/** From the key alone or from the whole code Adsterra gives. */
export function bannerKey(text: string | null): string | null {
  const t = text?.trim().toLowerCase() ?? ''
  return t ? t.match(/(?<![0-9a-f])[0-9a-f]{32}(?![0-9a-f])/)?.[0] ?? t : null
}
export function adsterraErrors(n: Adsterra): Partial<Record<AdPosition, { phone?: string, wide?: string }>> {
  const out: ReturnType<typeof adsterraErrors> = {}
  const good = (k: string | null) => /^[0-9a-f]{32}$/.test(k ?? '')
  const text = 'Cole o código do banner, ou só a chave de 32 letras e números.'
  for (const p of n.places.filter(p => p.source !== 'OWN')) {
    const [phone, wide] = [bannerKey(p.phoneKey), bannerKey(p.wideKey)]
    const e = { ...(!good(phone) && { phone: text }), ...(wide && !good(wide) && { wide: text }) }
    if (Object.keys(e).length) out[p.position] = e
  }
  return out
}
