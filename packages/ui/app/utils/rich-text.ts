/**
 * Texts written in the panel, in a small part of Markdown: `## ` and `### `
 * for titles, `- ` or `1. ` for lists, `**bold**` and `[text](address)`. It
 * becomes data, never HTML: whatever else is written shows up as text.
 */
export type RichInline = string | { bold: RichInline[] } | { href: string, text: RichInline[] }
export type RichBlock
  = | { kind: 'h2', id: string, text: RichInline[] }
    | { kind: 'h3', id: string, text: RichInline[] }
    /** one entry for each line */
    | { kind: 'p', lines: RichInline[][] }
    | { kind: 'ul', items: RichInline[][] }
    | { kind: 'ol', items: RichInline[][] }
    /** a line with only `{contato}` */
    | { kind: 'contact' }

/** Pages of the site, parts of the page, other sites and e-mails; no `javascript:`. */
export function safeHref(href: string): boolean {
  return /^(?:\/(?![/\\])|#|https?:\/\/|mailto:)/i.test(href)
}

export function richInline(text: string): RichInline[] {
  const out: RichInline[] = []
  let from = 0
  for (const m of text.matchAll(/\*\*(.+?)\*\*|\[([^[\]]+)\]\(([^()\s]+)\)/g)) {
    const [all, bold, label, href] = m
    if (href !== undefined && !safeHref(href)) continue
    if (m.index > from) out.push(text.slice(from, m.index))
    out.push(bold !== undefined ? { bold: richInline(bold) } : { href: href!, text: richInline(label!) })
    from = m.index + all.length
  }
  if (from < text.length) out.push(text.slice(from))
  return out
}

function plain(text: RichInline[]): string {
  return text.map(t => typeof t === 'string' ? t : plain('bold' in t ? t.bold : t.text)).join('')
}

/** `Direitos autorais` as `direitos-autorais`, for links like `/termos#moedas`. */
export function anchorOf(title: string): string {
  return title.normalize('NFD').replace(/[\u0300-\u036F]/g, '').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '')
}

/** Ids of the layout around the text: the skip link and the search. */
const TAKEN = ['conteudo', 'busca']

/**
 * Leaves out the lines between `{vendas}` or `{doacoes}` and `{fim}` when that
 * part of the site is off. The marks go away either way.
 */
export function textParts(source: string, on: { vendas: boolean, doacoes: boolean }): string {
  let hidden = false
  return source.split(/\r?\n/).filter((raw) => {
    const mark = /^\{(vendas|doacoes|fim)\}$/.exec(raw.trim())?.[1]
    if (!mark) return !hidden
    hidden = mark !== 'fim' && !on[mark as keyof typeof on]
    return false
  }).join('\n')
}

export function parseRichText(source: string): RichBlock[] {
  const blocks: RichBlock[] = []
  const used = new Set<string>(TAKEN)
  let open = false // the last block goes on in the next line
  for (const raw of source.split(/\r?\n/)) {
    const line = raw.trim()
    if (!line) {
      open = false
      continue
    }
    const title = /^(#{1,3})\s+(.+)$/.exec(line)
    const item = /^(?:([-*])|\d{1,3}[.)])\s+(.+)$/.exec(line)
    const last = open ? blocks.at(-1) : undefined
    if (title) {
      const text = richInline(title[2]!)
      const base = anchorOf(plain(text)) || 'parte'
      let id = base
      for (let n = 2; used.has(id); n++) id = `${base}-${n}`
      used.add(id)
      blocks.push({ kind: title[1] === '###' ? 'h3' : 'h2', id, text })
      open = false
    }
    else if (line === '{contato}') {
      blocks.push({ kind: 'contact' })
      open = false
    }
    else if (item) {
      const kind = item[1] ? 'ul' : 'ol'
      const text = richInline(item[2]!)
      if (last?.kind === kind) last.items.push(text)
      else blocks.push({ kind, items: [text] })
      open = true
    }
    else {
      if (last?.kind === 'p') last.lines.push(richInline(line))
      else blocks.push({ kind: 'p', lines: [richInline(line)] })
      open = true
    }
  }
  return blocks
}
