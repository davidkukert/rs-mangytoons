/** Shapes of the data the reader requests (subset of docs/api/schema.graphql). */

export interface Term { id: string, slug: string, name: string }
export interface Creator { id: string, name: string }
export interface Image { url: string, width: number, height: number, variants?: { url: string, width: number }[] | null }
/** Covers have a fixed shape: the height may be left out of a query. */
export type CoverImage = Omit<Image, 'height'> & { height?: number }
export interface PageInfo { hasNextPage: boolean, endCursor: string | null }
export interface Connection<T> { nodes: T[], pageInfo: PageInfo, totalCount: number }

/** What the account wants to be told about, and where. */
export interface NotificationPreference { topic: 'NEW_CHAPTER' | 'COMMENT_REPLY' | 'NEW_LIST' | 'ACCESS_ENDING', channel: 'BELL' | 'PUSH' | 'EMAIL', enabled: boolean }
/** Where notices can arrive besides the bell. */
export interface DeliveryOptions {
  /** null: push is off in the site */
  pushPublicKey: string | null
  /** this session gets push messages */
  pushHere: boolean
  emailAvailable: boolean
  emailConfirmed: boolean
}

export type LibraryStatus = 'READING' | 'PLAN_TO_READ' | 'COMPLETED' | 'ON_HOLD' | 'DROPPED'
export type WorkDirectionValue = 'RTL' | 'LTR' | 'VERTICAL'

export interface ChapterRef {
  id: string
  displayNumber: string
  title: string
}

export interface ProgressRef {
  pageNumber: number
  completed: boolean
  chapter: (ChapterRef & { next?: ChapterRef | null }) | null
}

/** Where "continue reading" should go: the next chapter once one is finished. */
export function resumeTarget(p: ProgressRef | null | undefined): { chapter: ChapterRef, page: number | null } | null {
  if (!p?.chapter) return null
  if (p.completed && p.chapter.next) return { chapter: p.chapter.next, page: null }
  return { chapter: p.chapter, page: p.completed ? null : p.pageNumber }
}

export interface WorkCard {
  id: string
  slug: string
  title: string
  type: string
  status: string
  /** `null` until there are enough ratings */
  ratingAverage: number | null
  cover: Image | null
  latestChapter: (ChapterRef & { publishedAt: string | null }) | null
}

/** A work in the home page's featured carousel. */
export interface FeaturedWork extends WorkCard {
  synopsis: string
  genres: Term[]
  chapters: { nodes: { id: string }[] }
}

/** A hand-picked list of works. */
export interface CollectionRail {
  id: string
  slug: string
  title: string
  works: WorkCard[]
}
export interface CollectionDetail extends CollectionRail {
  /** who made the list it came from */
  credit: string | null
  description: string
  workCount: number
}

/** `state` only comes for the owner's lists. */
export type ReadingListState = 'PRIVATE' | 'PUBLIC' | 'IN_REVIEW' | 'REFUSED' | 'HIDDEN'
export interface ReadingListTexts { id: string, title: string, description: string, state: ReadingListState | null }
export interface ReadingListCard extends ReadingListTexts {
  updatedAt: string
  workCount: number
  owner: string | null
  previews: { id: string, title: string, cover: Image | null }[]
}
/** Someone who edits a list with its owner. */
export interface ListMember { id: string, name: string, me: boolean }

/** Someone's public list. */
/** The reader's own page and what they chose to show. */
export interface MyProfile {
  /** null until saved for the first time */
  id: string | null
  state: ReadingListState
  isPublic: boolean
  bio: string
  showLists: boolean
  showSince: boolean
  followerCount: number
}

export interface PublicProfile {
  id: string
  name: string
  bio: string
  since: string | null
  followerCount: number
  showsLists: boolean
  mine: boolean
  /** others can open it now */
  listed: boolean
  following: boolean
  /** by the viewer */
  blocked: boolean
  reported: boolean
}

export interface PublicListCard {
  id: string
  title: string
  owner: string | null
  workCount: number
  likeCount: number
  previews: { id: string, title: string, cover: Image | null }[]
}

/** A chapter that will come out. */
export interface ScheduledChapter {
  displayNumber: string
  scheduledAt: string
  /** paid at first */
  paid: boolean
  /** when everyone can read it, if it is paid and has a date */
  freeAt: string | null
  work: WorkCard
}

export interface WorkDetail extends WorkCard {
  nextRelease: Omit<ScheduledChapter, 'work'> | null
  /** only the first one */
  chapters: { nodes: { id: string }[] }
  altTitles: string[]
  synopsis: string
  releaseYear: number | null
  contentRating: string
  readingDirection: WorkDirectionValue
  originalLanguage: string
  chapterCount: number
  favoriteCount: number
  ratingCount: number
  genres: Term[]
  categories: Term[]
  tags: Term[]
  authors: Creator[]
  artists: Creator[]
  volumes: { id: string, number: number, title: string }[]
  /** public catalogs to credit */
  sources: { source: string, url: string }[]
  viewer: {
    inLibrary: boolean
    libraryStatus: LibraryStatus | null
    isFavorite: boolean
    notificationsMuted: boolean
    /** the reader's own score, 1 to 10 */
    rating: number | null
    /** finished a chapter, or already rated */
    canRate: boolean
    progress: ProgressRef | null
  } | null
}

/** What changes in a work when the reader rates it. */
export interface WorkRating {
  ratingAverage: number | null
  ratingCount: number
  viewer: { rating: number | null, canRate: boolean } | null
}

export interface ChapterListItem extends ChapterRef {
  /** who translated it */
  groups: { name: string }[]
  number: number
  volumeId: string | null
  pageCount: number
  publishedAt: string | null
  /** not free for everyone (yet) */
  paid: boolean
  /** paid, and the reader can't read it */
  locked: boolean
  /** to open it for good (null: only subscribers) */
  coins: number | null
  /** when a paid chapter will be free, if it has a date */
  freeAt: string | null
  readState: { pageNumber: number, completed: boolean } | null
}

export interface CoinPackage { id: string, name: string, coins: number, priceCents: number }
export interface CoinEntry {
  id: string
  kind: 'PURCHASE' | 'REFUND' | 'UNLOCK' | 'UNLOCK_RETURNED' | 'COURTESY' | 'CORRECTION'
  /** below zero when they left */
  coins: number
  note: string
  createdAt: string
  item: string | null
  displayNumber: string | null
  workTitle: string | null
}
export interface Wallet { balance: { total: number, bought: number, given: number }, orders: Order[] }

export interface Plan { id: string, name: string, days: number, priceCents: number, isActive: boolean }
/** what the panel turned on */
export interface SiteParts {
  /** there are groups that translate to show */
  groups: boolean
  /** readers can ask for one */
  groupRequests: boolean
  /** subscriptions, coins and paid chapters */
  sales: boolean
  donations: boolean
  /** donations are pretended */
  donationsTest: boolean
}
export interface Offer {
  open: boolean
  /** payments are pretended */
  test: boolean
  /** to give up and get everything back */
  regretDays: number
  plans: Plan[]
  packages: CoinPackage[]
  seller: { name: string, document: string, address: string, email: string } | null
}
export interface Order {
  id: string
  /** of the plan or the package */
  planName: string
  days: number
  /** zero for a plan */
  coins: number
  priceCents: number
  status: 'OPEN' | 'PAID' | 'EXPIRED' | 'REFUNDING' | 'REFUNDED'
  isRenewal: boolean
  checkoutUrl: string | null
  createdAt: string
  paidAt: string | null
  canRegret: boolean
}
export interface ReaderSubscription { accessUntil: string | null, renewal: Plan | null, orders: Order[] }

export interface ReaderChapter extends ChapterRef {
  /** who translated it (chapters downloaded before 0.11 don't say) */
  groups?: { slug: string, name: string }[]
  /** when a paid chapter will be free, if it has a date */
  freeAt: string | null
  /** to open it for good (null: only subscribers) */
  coins: number | null
  /** paid, and the reader can't read it: no pages */
  locked: boolean
  pageCount: number
  pages: { number: number, image: Image }[]
  readState: { pageNumber: number, completed: boolean } | null
  previous: ChapterRef | null
  next: ChapterRef | null
  work: { id: string, slug: string, title: string, readingDirection: WorkDirectionValue, cover: Image | null } | null
}

export interface User {
  id: string
  email: string
  username: string
  displayName: string
  roles: string[]
  createdAt: string
}

export interface AuthPayload {
  accessToken: string
  refreshToken: string
  accessTokenExpiresAt: string
  refreshTokenExpiresAt: string
  user: User
}

export interface SessionInfo {
  id: string
  createdAt: string
  lastUsedAt: string
  userAgent: string | null
  ip: string | null
  current: boolean
}

export interface ReadingStats {
  chaptersCompleted: number
  chaptersStarted: number
  worksStarted: number
  pagesRead: number
  favorites: number
  activeDaysLast30: number
  lastReadAt: string | null
  library: { total: number, reading: number, planToRead: number, completed: number, onHold: number, dropped: number }
}

export interface ReaderComment {
  id: string
  state: 'VISIBLE' | 'HIDDEN' | 'DELETED'
  /** null when hidden or deleted */
  body: string | null
  author: string | null
  spoiler: boolean
  createdAt: string
  editedAt: string | null
  replyCount: number
  mine: boolean
  /** by the viewer */
  reported: boolean
  /** the viewer blocked the author */
  blocked: boolean
  /** while the author has a public page */
  authorProfileId: string | null
}

/** Where a conversation happens. */
export type CommentPlace = { chapterId: string } | { listId: string }

/** The comments section of a chapter or list for the viewer. */
export interface CommentSpace {
  enabled: boolean
  count: number
  suspension: { until: string | null } | null
}

/** A group that translates. */
export interface GroupCard {
  id: string
  slug: string
  name: string
  status: 'ACTIVE' | 'CLOSED'
  workCount: number
  chapterCount: number
  logo: Image | null
}
export interface GroupPage extends GroupCard {
  description: string
  links: { label: string, url: string }[]
  donationUrl: string | null
  followerCount: number
  following: boolean
  people: { displayName: string, role: 'LEADER' | 'MEMBER' }[]
}
