/**
 * Bulk chapter import: turns the contents of ZIP/CBZ files into chapters to
 * review. Pure functions; reading the archives is in `zip.ts` and sending
 * them in `import-runner.ts`.
 */
import { MAX_FILE_BYTES, naturalCompare } from './upload'

export const MAX_PAGES = 1000

/** One file inside an archive. */
export interface ArchiveEntry {
  path: string
  size: number
  encrypted: boolean
  /** extracts the file (only when it is about to be sent) */
  read: (type: string) => Promise<Blob>
}

export interface ImportPage {
  name: string
  size: number
  type: string
  read: () => Promise<Blob>
}

export interface ImportChapter {
  key: string
  /** archive, and folder inside it, the chapter came from */
  source: string
  number: string
  title: string
  volumeId: string
  /** volume number found in the name but missing from the work */
  missingVolume: number | null
  pages: ImportPage[]
  /** files left out that look like content, for the operator to check */
  ignored: string[]
  encrypted: boolean
  included: boolean
}

const TYPE_BY_EXTENSION: Record<string, string> = { jpg: 'image/jpeg', jpeg: 'image/jpeg', png: 'image/png', webp: 'image/webp', gif: 'image/gif' }

const extension = (path: string) => /\.([^./]+)$/.exec(path)?.[1]?.toLowerCase() ?? ''

/** Files the operating system or reading apps leave in archives: not worth mentioning. */
export function isSystemFile(path: string): boolean {
  const parts = path.split('/')
  const name = parts.at(-1) ?? ''
  return parts.includes('__MACOSX') || name.startsWith('.') || /^(thumbs\.db|desktop\.ini|comicinfo\.xml)$/i.test(name)
}

export interface ParsedName { number: string, volume: number | null, title: string }

const NUM = String.raw`(\d+(?:[.,]\d+)?)`
const VOLUME = /(?:^|[^\p{L}])(?:volume|vol|v)[\s._-]*(\d+)/iu
const CHAPTER = new RegExp(String.raw`(?:^|[^\p{L}])(?:cap[ií]tulo|cap|chapter|chap|ch|c|epis[oó]dio|episode|ep)[\s._#-]*${NUM}`, 'iu')
const LEADING = new RegExp(String.raw`^\s*#?${NUM}\s*(?:[-–—_:.]|$)`, 'u')

const normalize = (n: string) => String(Number(n.replace(',', '.')))

/** Chapter number, volume and title guessed from a file or folder name. */
export function parseChapterName(raw: string): ParsedName {
  // NFC: names zipped on macOS come with separate accents
  const name = raw.normalize('NFC').replace(/\[[^\]]*\]|\([^)]*\)/g, ' ')
  const vol = VOLUME.exec(name)
  const rest = vol ? `${name.slice(0, vol.index)} ${name.slice(vol.index + vol[0].length)}` : name
  const volume = vol ? Number(vol[1]) : null
  const m = CHAPTER.exec(rest) ?? LEADING.exec(rest)
  if (m) {
    const title = rest.slice(m.index + m[0].length).replace(/_/g, ' ').replace(/^[\s\-–—:.]+|[\s\-–—:]+$/g, '').replace(/\s+/g, ' ')
    return { number: normalize(m[1]!), volume, title }
  }
  // "Nome da obra 012": the last number, with no title to tell apart
  const last = [...rest.matchAll(new RegExp(NUM, 'g'))].at(-1)
  return { number: last ? normalize(last[1]!) : '', volume, title: '' }
}

export interface ArchiveOptions {
  volumes: { id: string, number: number }[]
}

/**
 * Chapters of one archive. A CBZ is one chapter, whatever folders it has; in
 * a ZIP every folder with images is one, and loose images form another.
 */
export function chaptersFromArchive(fileName: string, entries: ArchiveEntry[], o: ArchiveOptions): ImportChapter[] {
  const base = fileName.replace(/\.(cbz|zip)$/i, '')
  const single = /\.cbz$/i.test(fileName)
  const groups = new Map<string, ArchiveEntry[]>()
  for (const e of entries) {
    if (isSystemFile(e.path)) continue
    const dir = single ? '' : e.path.split('/').slice(0, -1).join('/')
    groups.set(dir, [...(groups.get(dir) ?? []), e])
  }
  const out: ImportChapter[] = []
  for (const [dir, files] of groups) {
    const images = files.filter(f => TYPE_BY_EXTENSION[extension(f.path)])
    const ignored = files.filter(f => !TYPE_BY_EXTENSION[extension(f.path)]).map(f => f.path)
    if (!images.length && !ignored.length) continue
    const name = dir.split('/').at(-1) || base
    const parsed = parseChapterName(name)
    // "Volume 2/Capítulo 10": the volume may be in a folder above
    const volume = parsed.volume ?? dir.split('/').slice(0, -1).map(p => parseChapterName(p).volume).findLast(v => v !== null) ?? null
    const known = o.volumes.find(v => v.number === volume)
    out.push({
      key: `${fileName}/${dir}`,
      source: dir ? `${fileName} › ${dir}` : fileName,
      number: parsed.number,
      title: parsed.title.slice(0, 300),
      volumeId: known?.id ?? '',
      missingVolume: volume !== null && !known ? volume : null,
      pages: images.sort((a, b) => naturalCompare(a.path, b.path)).map((f) => {
        const type = TYPE_BY_EXTENSION[extension(f.path)]!
        return { name: f.path.split('/').at(-1)!, size: f.size, type, read: () => f.read(type) }
      }),
      ignored,
      encrypted: images.some(f => f.encrypted),
      included: images.length > 0,
    })
  }
  return out
}

/** Chapters in reading order: by number, those without one at the end. */
export function sortChapters(list: ImportChapter[]): ImportChapter[] {
  const n = (c: ImportChapter) => parseNumber(c.number) ?? Infinity
  return [...list].sort((a, b) => (n(a) === n(b) ? naturalCompare(a.source, b.source) : n(a) - n(b)))
}

export function parseNumber(text: string): number | null {
  const t = text.trim().replace(',', '.')
  return /^\d+(\.\d+)?$/.test(t) ? Number(t) : null
}

export interface Issue { text: string, blocking: boolean }

/** What to fix or check in a chapter. `taken`: numbers the work already has. */
export function chapterIssues(c: ImportChapter, all: ImportChapter[], taken: ReadonlySet<number>): Issue[] {
  const out: Issue[] = []
  const block = (text: string) => out.push({ text, blocking: true })
  const note = (text: string) => out.push({ text, blocking: false })
  const number = parseNumber(c.number)
  if (number === null) block(c.number.trim() ? 'Número inválido' : 'Informe o número')
  else if (taken.has(number)) block('A obra já tem este capítulo')
  else if (all.some(x => x !== c && x.included && parseNumber(x.number) === number)) block('Número repetido na lista')
  if (!c.pages.length) block('Nenhuma imagem aceita')
  if (c.pages.length > MAX_PAGES) block(`Mais de ${MAX_PAGES} páginas`)
  if (c.encrypted) block('Arquivo protegido por senha')
  const big = c.pages.filter(p => p.size > MAX_FILE_BYTES)
  if (big.length) block(`Imagem maior que ${MAX_FILE_BYTES / 1024 / 1024} MB: ${big[0]!.name}`)
  const empty = c.pages.filter(p => p.size === 0)
  if (empty.length) block(`Imagem vazia: ${empty[0]!.name}`)
  if (c.missingVolume !== null) note(`A obra não tem o volume ${c.missingVolume}`)
  if (c.ignored.length) note(`${c.ignored.length} arquivo(s) ignorado(s): ${c.ignored.slice(0, 3).map(p => p.split('/').at(-1)).join(', ')}${c.ignored.length > 3 ? '…' : ''}`)
  return out
}

/**
 * Reading order after an import: when the work was in ascending order, keeps
 * it so (new chapters enter at the end). Null when nothing has to change.
 */
export function orderAfterImport(chapters: { id: string, number: number }[], imported: ReadonlySet<string>): string[] | null {
  const ascending = (l: { number: number }[]) => l.every((c, i) => i === 0 || l[i - 1]!.number <= c.number)
  if (!ascending(chapters.filter(c => !imported.has(c.id))) || ascending(chapters)) return null
  return [...chapters].sort((a, b) => a.number - b.number).map(c => c.id)
}

/** Publication times: the first, then one every `everyDays` at the same local time. */
export function scheduleTimes(first: Date, count: number, everyDays: number): Date[] {
  return Array.from({ length: count }, (_, i) => {
    const d = new Date(first)
    d.setDate(d.getDate() + i * everyDays)
    return d
  })
}
