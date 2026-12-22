/** Notices of the team, shown under the header until the reader closes them. */

export interface Announcement {
  id: string
  message: string
  tone: 'INFO' | 'WARNING'
  linkUrl: string | null
  linkLabel: string | null
  endsAt: string | null
}

/** The notice to show: the most recent one still open and not ended. */
export function currentAnnouncement(list: readonly Announcement[], dismissed: readonly string[], now = Date.now()): Announcement | null {
  return list.find(a => !dismissed.includes(a.id) && (!a.endsAt || Date.parse(a.endsAt) > now)) ?? null
}

/** Reads the closed notices saved in the browser (anything unexpected counts as none). */
export function parseDismissed(raw: string | null): string[] {
  try {
    const v: unknown = JSON.parse(raw ?? '[]')
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : []
  }
  catch {
    return []
  }
}
