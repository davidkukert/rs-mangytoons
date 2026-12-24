import type { SourceLink } from '~/utils/sources'

export interface PageInfo { hasNextPage: boolean, endCursor: string | null }
export interface Connection<T> { nodes: T[], pageInfo: PageInfo, totalCount: number }
export interface Image { url: string, width: number, height: number, byteSize?: number, variants?: { url: string, width: number }[] | null }
export interface Named { id: string, name: string }

export interface AdminUser {
  id: string
  email: string
  username: string
  displayName: string
  permissions: string[]
  roles: string[]
  /** the panel stays closed until the second step is on */
  needsTwoFactor: boolean
  /** translation groups of the person */
  groups: { role: 'LEADER' | 'MEMBER', ready: boolean, group: Named }[]
}

export interface SiteSettings {
  adultWorks: boolean
  offAir: number
  /** older Android apps have to be updated */
  appMinVersion: string | null
  twoFactorForStaff: boolean
  staffWithoutTwoFactor: number
}

export interface AuthPayload {
  accessToken: string
  refreshToken: string
  accessTokenExpiresAt: string
  refreshTokenExpiresAt: string
  user: AdminUser
}

export interface WorkRow {
  id: string
  slug: string
  title: string
  type: string
  status: string
  publicationStatus: string
  /** for adults, while those works are off */
  offAir: boolean
  updatedAt: string
  deletedAt: string | null
  chapterCount: number
  /** the synopsis came in another language */
  synopsisUntranslated: boolean
  cover: Image | null
}

export interface WorkFull extends WorkRow {
  /** public catalogs its data came from */
  sources: SourceLink[]
  altTitles: string[]
  synopsis: string
  /** written for its link; empty when made from the title and the synopsis */
  shareTitle: string
  shareDescription: string
  /** readers see when the next chapters come out */
  showSchedule: boolean
  originalLanguage: string
  originCountry: string | null
  releaseYear: number | null
  contentRating: string
  readingDirection: string
  genres: Named[]
  categories: Named[]
  tags: Named[]
  authors: Named[]
  artists: Named[]
}

export interface Term {
  id: string
  slug: string
  name: string
  description: string
  deletedAt: string | null
}

export interface Creator {
  id: string
  slug: string
  name: string
  altNames: string[]
  bio: string
  deletedAt: string | null
}

export interface Volume { id: string, number: number, title: string, deletedAt: string | null }

export type ReviewState = 'WAITING' | 'APPROVED' | 'RETURNED'

export interface ChapterRow {
  id: string
  number: number
  displayNumber: string
  title: string
  language: string
  position: number
  volumeId: string | null
  publicationStatus: string
  pageCount: number
  publishedAt: string | null
  /** set while a draft waits for its automatic publication */
  scheduledAt: string | null
  /** not free for everyone (yet) */
  paid: boolean
  /** when it will be free, if it is paid and has a date */
  freeAt: string | null
  updatedAt: string
  deletedAt: string | null
  /** who translated it (only in the list of a work) */
  groups?: Named[]
  /** the last time a group sent it */
  review?: { state: ReviewState } | null
}

export interface PageRow { id: string, number: number, image: Image & { contentType: string, byteSize: number } }

export interface UserRow {
  id: string
  email: string
  username: string
  displayName: string
  status: string
  roles: string[]
  createdAt: string
  lastLoginAt: string | null
}

export interface Role { id: string, key: string, name: string, description: string, isSystem: boolean, permissions: string[] }
export interface PermissionInfo { key: string, description: string }

export interface AuditEntry {
  id: string
  action: string
  entityType: string
  entityId: string | null
  changes: Record<string, unknown>
  requestId: string | null
  createdAt: string
  actor: { id: string, username: string, displayName: string } | null
}

export interface BulkResult { succeeded: string[], failed: { id: string, code: string, message: string }[] }
