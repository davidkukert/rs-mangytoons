/** Moderation of comments, public lists and profiles. */

export interface ModeratedAuthor { id: string, displayName: string, username: string, suspended: boolean }

export interface ModeratedComment {
  id: string
  version: number
  body: string
  spoiler: boolean
  hidden: boolean
  isReply: boolean
  createdAt: string
  editedAt: string | null
  words: string[]
  reports: { reason: string, count: number }[]
  author: ModeratedAuthor | null
  /** the chapter and its work, or the list */
  chapterId: string | null
  chapterDisplayNumber: string | null
  chapterTitle: string | null
  workId: string | null
  workTitle: string | null
  /** comments are on in the work */
  workCommentsEnabled: boolean | null
  listId: string | null
  listTitle: string | null
}

/** A list or a profile: its name and a longer text. */
export interface ModeratedText {
  id: string
  version: number
  title: string
  description: string
  hidden: boolean
  awaitsApproval: boolean
  updatedAt: string
  words: string[]
  reports: { reason: string, count: number }[]
  author: ModeratedAuthor
}

export interface CommentSettings {
  enabled: boolean
  bannedWords: string[]
  suspensions: { userId: string, displayName: string, username: string, until: string | null, reason: string, createdAt: string }[]
  disabledWorks: { id: string, title: string }[]
}

export const COMMENT_REASON_LABEL: Record<string, string> = {
  OFFENSIVE: 'Ofensa',
  SPOILER: 'Spoiler sem aviso',
  SPAM: 'Propaganda',
  OTHER: 'Outro motivo',
}

/** How the API compares words: no case, no accents. */
const fold = (s: string) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()

/** The text in pieces, with the banned words (as whole words) marked. */
export function highlight(text: string, words: readonly string[]): { text: string, hit: boolean }[] {
  const tokens = [...text.matchAll(/[\p{L}\p{N}\p{M}]+/gu)].map(m => ({ start: m.index, end: m.index + m[0].length, folded: fold(m[0]) }))
  const ranges: [number, number][] = []
  for (const word of words) {
    const parts = [...word.matchAll(/[\p{L}\p{N}\p{M}]+/gu)].map(m => fold(m[0]))
    if (!parts.length) continue
    for (let i = 0; i + parts.length <= tokens.length; i++) {
      if (parts.every((p, j) => tokens[i + j]!.folded === p)) ranges.push([tokens[i]!.start, tokens[i + parts.length - 1]!.end])
    }
  }
  ranges.sort((a, b) => a[0] - b[0] || b[1] - a[1])
  const out: { text: string, hit: boolean }[] = []
  let at = 0
  for (const [start, end] of ranges) {
    if (end <= at) continue
    const from = Math.max(start, at)
    if (from > at) out.push({ text: text.slice(at, from), hit: false })
    out.push({ text: text.slice(from, end), hit: true })
    at = end
  }
  if (at < text.length) out.push({ text: text.slice(at), hit: false })
  return out
}
