const USER = 'id email username displayName permissions roles needsTwoFactor groups { role ready group { id name } }'
const AUTH = `accessToken refreshToken accessTokenExpiresAt refreshTokenExpiresAt user { ${USER} }`
const IMAGE = 'url width height variants { url width }'
const WORK_ROW = `id slug title type status publicationStatus offAir updatedAt deletedAt chapterCount synopsisUntranslated cover { ${IMAGE} }`
const WORK_FULL = `${WORK_ROW} altTitles synopsis shareTitle shareDescription showSchedule originalLanguage originCountry releaseYear contentRating readingDirection
  genres { id name } categories { id name } tags { id name } authors { id name } artists { id name } sources { source externalId url }`
const TERM = 'id slug name description deletedAt'
const CREATOR = 'id slug name altNames bio deletedAt'
const CHAPTER = 'id number displayNumber title language position volumeId publicationStatus pageCount publishedAt scheduledAt paid freeAt updatedAt deletedAt'
const PAGE = 'id number image { url width height contentType byteSize }'
const USER_ROW = 'id email username displayName status roles createdAt lastLoginAt'
const ROLE = 'id key name description isSystem permissions'
const AUDIT = 'id action entityType entityId changes requestId createdAt actor { id username displayName }'

export const ME = `query Me { me { ${USER} } }`
export const PING = 'query Ping { me { id } }'
export const LOGIN = `mutation Login($i: LoginInput!) { login(input: $i) { ${AUTH} } }`
export const LOGOUT = 'mutation Logout { logout }'

export const DASHBOARD = `query Dashboard($days: Int!) {
  adminDashboard(days: $days) {
    totals {
      worksPublished worksDraft worksArchived worksDeleted chaptersPublished chaptersDraft chaptersDeleted
      pages mediaBytes mediaPendingGc usersTotal usersActive usersSuspended usersNewLast7Days readersActiveLast7Days sessionsActive
    }
    activity { day newUsers chaptersPublished activeReaders }
    topWorks { id title slug viewCount favorites lastChapterAt cover { ${IMAGE} } }
    upcomingChapters { id workId workTitle displayNumber title scheduledAt }
  }
}`

export const WORKS = `query Works($filter: WorkFilterInput, $sort: WorkSort!, $after: String) {
  works(filter: $filter, sort: $sort, first: 25, after: $after) {
    totalCount pageInfo { hasNextPage endCursor } nodes { ${WORK_ROW} }
  }
}`
export const WORK = `query Work($id: ID!) { work(id: $id) { ${WORK_FULL} } }`
export const WORK_INSIGHTS = `query WorkInsights($w: ID!) {
  workInsights(workId: $w) {
    readers readersLast30Days viewCount favorites ratingCount ratingAverage ratingDistribution
    library { total reading planToRead completed onHold dropped }
    chapters { id displayNumber title readers finished stopped }
  }
}`
export const SITE_STATS = `query SiteStats($d: Int!, $w: ID) {
  siteStats(days: $d, workId: $w) {
    days { day reads finishes visitorReads newAccounts subscriptions { sold ended refunded } }
    works { id title reads finishes }
    chapters { id workId workTitle displayNumber title reads finishes stopped }
  }
}`
export const CREATE_WORK = `mutation CreateWork($i: CreateWorkInput!) { createWork(input: $i) { id } }`
export const UPDATE_WORK = `mutation UpdateWork($id: ID!, $i: UpdateWorkInput!) { updateWork(id: $id, input: $i) { ${WORK_FULL} } }`
export const WORK_ACTION = (name: 'publishWork' | 'unpublishWork' | 'archiveWork' | 'deleteWork' | 'restoreWork') =>
  `mutation WorkAction($id: ID!) { ${name}(id: $id) { ${WORK_FULL} } }`
export const PURGE_WORK = 'mutation PurgeWork($id: ID!) { purgeWork(id: $id) }'
export const BULK_WORKS = 'mutation Bulk($ids: [ID!]!, $action: BulkWorkAction!) { bulkWorkAction(ids: $ids, action: $action) { succeeded failed { id code message } } }'
const SITE = 'adultWorks offAir twoFactorForStaff staffWithoutTwoFactor appMinVersion'
export const SITE_SETTINGS = `query SiteSettings { siteSettings { ${SITE} } myTwoFactor { available enabled recoveryCodesLeft required } }`
export const SET_APP_MIN_VERSION = `mutation AppMinVersion($v: String) { setAppMinVersion(version: $v) { ${SITE} } }`
export const SET_ADULT_WORKS = `mutation AdultWorks($e: Boolean!, $r: Boolean!) { setAdultWorks(enabled: $e, takesResponsibility: $r) { ${SITE} } }`
export const SET_TWO_FACTOR_FOR_STAFF = `mutation TwoFactorForStaff($e: Boolean!) { setTwoFactorForStaff(enabled: $e) { ${SITE} } }`
export const WORK_SOURCES = 'query WorkSources { workSources { source enabled } }'
export const SET_WORK_SOURCE = 'mutation SetWorkSource($s: WorkSource!, $e: Boolean!) { setWorkSource(source: $s, enabled: $e) }'
export const SEARCH_WORK_SOURCE = 'query SearchWorkSource($s: WorkSource!, $t: String!) { searchWorkSource(source: $s, text: $t) { source problem hits { externalId title type releaseYear status } } }'
export const SOURCE_THUMBNAILS = 'query SourceThumbnails($s: WorkSource!, $t: String!) { searchWorkSource(source: $s, text: $t) { hits { externalId thumbnail { contentType base64 } } } }'
export const SOURCE_WORK = `query SourceWork($s: WorkSource!, $i: String!) { sourceWork(source: $s, externalId: $i) { problem work {
  externalId url title altTitles synopsis type status originalLanguage originCountry releaseYear contentRating readingDirection hasCover
  genres { name id } categories { name id } tags { name id } authors { name id } artists { name id } lookalikes { id title isSame isDeleted }
} } }`
export const LINK_WORK_SOURCE = 'mutation LinkWorkSource($w: ID!, $l: WorkSourceInput!) { linkWorkSource(workId: $w, link: $l) }'
export const UNLINK_WORK_SOURCE = 'mutation UnlinkWorkSource($w: ID!, $s: WorkSource!) { unlinkWorkSource(workId: $w, source: $s) }'
export const SOURCE_COVER = 'query SourceCover($s: WorkSource!, $i: String!) { sourceCover(source: $s, externalId: $i) { contentType base64 } }'
export const SET_COVER = `mutation SetCover($w: ID!, $f: Upload!) { setWorkCover(workId: $w, file: $f) { cover { ${IMAGE} } } }`
export const REMOVE_COVER = 'mutation RemoveCover($w: ID!) { removeWorkCover(workId: $w) { id } }'

// ----- reports from readers -----
export const PENDING_COUNTS = 'query PendingCounts($reports: Boolean!, $comments: Boolean!, $claims: Boolean!, $groups: Boolean!) { waitingFromGroups @include(if: $groups) { chapters suggestions requests reports } waitingClaimCount @include(if: $claims) openReportCount @include(if: $reports) pendingCommentCount @include(if: $comments) pendingListCount @include(if: $comments) pendingProfileCount @include(if: $comments) }'
export const REPORT_QUEUE = `query ReportQueue($s: ReportStatus!, $after: String) {
  reportQueue(status: $s, first: 20, after: $after) {
    totalCount pageInfo { hasNextPage endCursor }
    nodes { chapterId displayNumber title workId workTitle count lastReportedAt reports { id kind pageNumber details createdAt closedAt } }
  }
}`
export const SET_REPORT_STATUS = 'mutation SetReportStatus($ids: [ID!]!, $s: ReportStatus!) { setReportStatus(ids: $ids, status: $s) }'

// ----- comments -----
export const COMMENT_QUEUE = `query CommentQueue($s: CommentQueueStatus!, $after: String) {
  commentQueue(status: $s, first: 20, after: $after) {
    totalCount pageInfo { hasNextPage endCursor }
    nodes {
      id version body spoiler hidden isReply createdAt editedAt words reports { reason count } author { id displayName username suspended }
      chapterId chapterDisplayNumber chapterTitle workId workTitle workCommentsEnabled listId listTitle
    }
  }
}`
export const MODERATE_COMMENT = 'mutation ModerateComment($id: ID!, $v: Int!, $a: ModerationAction!) { moderateComment(id: $id, version: $v, action: $a) }'
export const LIST_QUEUE = `query ListQueue($s: CommentQueueStatus!, $after: String) {
  queue: listQueue(status: $s, first: 20, after: $after) {
    totalCount pageInfo { hasNextPage endCursor }
    nodes { id version title description hidden awaitsApproval updatedAt words reports { reason count } author { id displayName username suspended } }
  }
}`
export const MODERATE_LIST = 'mutation ModerateList($id: ID!, $v: Int!, $d: ListDecision!) { moderateList(id: $id, version: $v, decision: $d) }'
/** With the names of the fields of a list, so both share a queue. */
export const PROFILE_QUEUE = `query ProfileQueue($s: CommentQueueStatus!, $after: String) {
  queue: profileQueue(status: $s, first: 20, after: $after) {
    totalCount pageInfo { hasNextPage endCursor }
    nodes { id version title: name description: bio hidden awaitsApproval updatedAt words reports { reason count } author { id displayName username suspended } }
  }
}`
export const MODERATE_PROFILE = 'mutation ModerateProfile($id: ID!, $v: Int!, $d: ListDecision!) { moderateProfile(id: $id, version: $v, decision: $d) }'
export const SET_PUBLIC_LISTS = 'mutation SetPublicLists($e: Boolean!) { setPublicListsEnabled(enabled: $e) }'
export const COMMENT_SETTINGS = '{ publicListsEnabled commentSettings { enabled bannedWords suspensions { userId displayName username until reason createdAt } disabledWorks { id title } } }'
export const ADD_BANNED_WORD = 'mutation AddBannedWord($w: String!) { addBannedWord(word: $w) { enabled } }'
export const REMOVE_BANNED_WORD = 'mutation RemoveBannedWord($w: String!) { removeBannedWord(word: $w) { enabled } }'
export const SUSPEND_COMMENTER = 'mutation SuspendCommenter($u: ID!, $d: Int, $r: String!) { suspendCommenter(userId: $u, days: $d, reason: $r) }'
export const UNSUSPEND_COMMENTER = 'mutation UnsuspendCommenter($u: ID!) { unsuspendCommenter(userId: $u) }'
export const WORK_COMMENTS = 'query WorkComments($w: ID!) { workCommentsEnabled(workId: $w) }'
export const SET_COMMENTS_ENABLED = 'mutation SetCommentsEnabled($w: ID, $e: Boolean!) { setCommentsEnabled(workId: $w, enabled: $e) }'

// ----- showcase (home page of the reader) -----
const SHOWCASE_WORK = `id title type publicationStatus cover { ${IMAGE} }`
const COLLECTION_ROW = 'id slug title description isPublished credit workCount(includeHidden: true)'
export const SHOWCASE_SEARCH = `query ShowcaseSearch($q: String!) {
  works(filter: { search: $q, publicationStatuses: [DRAFT, PUBLISHED, ARCHIVED] }, sort: POPULAR, first: 8) { nodes { ${SHOWCASE_WORK} } }
}`
export const FEATURED_SELECTION = `query FeaturedSelection { featuredSelection { ${SHOWCASE_WORK} } }`
export const SET_FEATURED = `mutation SetFeatured($ids: [ID!]!) { works: setFeaturedWorks(workIds: $ids) { ${SHOWCASE_WORK} } }`
export const COLLECTIONS = `query Collections { collections(first: 50, includeHidden: true) { ${COLLECTION_ROW} } }`
export const COLLECTION = `query Collection($id: ID!) {
  collection(id: $id) { ${COLLECTION_ROW} works(first: 100, includeHidden: true) { ${SHOWCASE_WORK} } }
}`
export const SAVE_COLLECTION = 'mutation SaveCollection($id: ID, $i: CollectionInput!) { saveCollection(id: $id, input: $i) { id } }'
export const PUBLIC_LISTS = 'query PublicLists($q: String) { publicLists(search: $q, sort: MOST_LIKED, first: 30) { nodes { id title owner workCount likeCount } } }'
export const COPY_LIST = 'mutation CopyList($l: ID!) { copyListToCollection(listId: $l) { id } }'
export const DELETE_COLLECTION = 'mutation DeleteCollection($id: ID!) { deleteCollection(id: $id) }'
export const REORDER_COLLECTIONS = 'mutation ReorderCollections($ids: [ID!]!) { reorderCollections(ids: $ids) { id } }'
export const ANNOUNCEMENTS = 'query Announcements { announcements(all: true) { id message tone linkUrl linkLabel startsAt endsAt } }'
export const SAVE_ANNOUNCEMENT = 'mutation SaveAnnouncement($id: ID, $i: AnnouncementInput!) { saveAnnouncement(id: $id, input: $i) { id } }'
export const DELETE_ANNOUNCEMENT = 'mutation DeleteAnnouncement($id: ID!) { deleteAnnouncement(id: $id) }'

const AD = 'id advertiser category altText linkUrl positions genreIds weight isPaused startsAt endsAt views clicks image { url width height } mobileImage { url width height }'
export const ADS = `query Ads { adsEnabled ads { ${AD} } }`
export const AD_DAYS = 'query AdDays($id: ID!, $d: Int!) { adDays(id: $id, days: $d) { day position views clicks } }'
const ADSTERRA_FIELDS = 'site app places { position source phoneKey phoneTall wideKey }'
export const ADSTERRA = `query Adsterra { adsterra { ${ADSTERRA_FIELDS} } }`
export const SAVE_ADSTERRA = `mutation SaveAdsterra($i: AdsterraInput!) { saveAdsterra(input: $i) { ${ADSTERRA_FIELDS} } }`
const NETWORK = 'enabled client places { position source slot }'
export const AD_NETWORK = `query AdNetwork { adNetwork { ${NETWORK} } }`
export const SAVE_AD_NETWORK = `mutation SaveAdNetwork($i: AdNetworkInput!) { saveAdNetwork(input: $i) { ${NETWORK} } }`
export const AD_GENRES = 'query AdGenres { genres { id name } }'
export const SAVE_AD = 'mutation SaveAd($id: ID, $i: AdInput!) { saveAd(id: $id, input: $i) { id } }'
export const SET_AD_PAUSED = 'mutation SetAdPaused($id: ID!, $p: Boolean!) { setAdPaused(id: $id, paused: $p) { id } }'
export const SET_ADS_ENABLED = 'mutation SetAdsEnabled($e: Boolean!) { setAdsEnabled(enabled: $e) }'
export const DELETE_AD = 'mutation DeleteAd($id: ID!) { deleteAd(id: $id) }'
export const TERMS = `query Terms($deleted: Boolean!) {
  genres(includeDeleted: $deleted) { ${TERM} }
  categories(includeDeleted: $deleted) { ${TERM} }
  tags(includeDeleted: $deleted) { ${TERM} }
}`
export const CREATE_TERM = `mutation CreateTerm($k: TaxonomyKind!, $i: TermInput!) { createTerm(kind: $k, input: $i) { ${TERM} } }`
export const UPDATE_TERM = `mutation UpdateTerm($k: TaxonomyKind!, $id: ID!, $i: TermInput!) { updateTerm(kind: $k, id: $id, input: $i) { ${TERM} } }`
export const DELETE_TERM = `mutation DeleteTerm($k: TaxonomyKind!, $id: ID!) { deleteTerm(kind: $k, id: $id) { ${TERM} } }`
export const RESTORE_TERM = `mutation RestoreTerm($k: TaxonomyKind!, $id: ID!) { restoreTerm(kind: $k, id: $id) { ${TERM} } }`

export const CREATORS = `query Creators($search: String, $deleted: Boolean!, $only: Boolean!, $after: String) {
  creators(search: $search, includeDeleted: $deleted, onlyDeleted: $only, first: 50, after: $after) {
    totalCount pageInfo { hasNextPage endCursor } nodes { ${CREATOR} }
  }
}`
export const CREATE_CREATOR = `mutation CreateCreator($i: CreatorInput!) { createCreator(input: $i) { ${CREATOR} } }`
export const UPDATE_CREATOR = `mutation UpdateCreator($id: ID!, $i: CreatorInput!) { updateCreator(id: $id, input: $i) { ${CREATOR} } }`
export const DELETE_CREATOR = `mutation DeleteCreator($id: ID!) { deleteCreator(id: $id) { ${CREATOR} } }`
export const RESTORE_CREATOR = `mutation RestoreCreator($id: ID!) { restoreCreator(id: $id) { ${CREATOR} } }`

/** 70 at a time: 80 of them pass the complexity the API accepts. */
export const WORK_CONTENT = `query WorkContent($id: ID!, $after: String) {
  work(id: $id) {
    id title slug
    volumes(includeDeleted: true) { id number title deletedAt }
    chapters(first: 70, after: $after, includeHidden: true) { totalCount pageInfo { hasNextPage endCursor } nodes { ${CHAPTER} groups { id name } review { state } } }
  }
}`
export const CREATE_VOLUME = 'mutation CreateVolume($w: ID!, $i: VolumeInput!) { createVolume(workId: $w, input: $i) { id } }'
export const UPDATE_VOLUME = 'mutation UpdateVolume($id: ID!, $i: VolumeInput!) { updateVolume(id: $id, input: $i) { id } }'
export const DELETE_VOLUME = 'mutation DeleteVolume($id: ID!) { deleteVolume(id: $id) { id } }'
export const RESTORE_VOLUME = 'mutation RestoreVolume($id: ID!) { restoreVolume(id: $id) { id } }'
export const CREATE_CHAPTER = `mutation CreateChapter($w: ID!, $g: ID, $i: ChapterInputGql!) { createChapter(workId: $w, groupId: $g, input: $i) { ${CHAPTER} } }`
export const REORDER_CHAPTERS = 'mutation ReorderChapters($w: ID!, $ids: [ID!]!) { reorderChapters(workId: $w, chapterIds: $ids) { id } }'

export const CHAPTER_DETAIL = `query ChapterDetail($id: ID!) {
  chapter(id: $id) { ${CHAPTER} review { state note publishAt submittedAt submittedBy group { id name } } work { id title slug publicationStatus volumes { id number title } } pages { ${PAGE} } }
}`
export const UPDATE_CHAPTER = `mutation UpdateChapter($id: ID!, $i: ChapterInputGql!) { updateChapter(id: $id, input: $i) { ${CHAPTER} } }`
export const CHAPTER_ACTION = (name: 'publishChapter' | 'unpublishChapter' | 'deleteChapter' | 'restoreChapter' | 'unscheduleChapter') =>
  `mutation ChapterAction($id: ID!) { ${name}(id: $id) { ${CHAPTER} } }`
export const SCHEDULE_CHAPTER = `mutation ScheduleChapter($id: ID!, $at: DateTime!) { scheduleChapter(id: $id, at: $at) { ${CHAPTER} } }`
export const UPLOAD_PAGES = `mutation UploadPages($c: ID!, $files: [Upload!]!) { uploadPages(chapterId: $c, files: $files) { ${PAGE} } }`
/** Safe to repeat: refused unless the chapter still has `$n` pages. */
export const IMPORT_PAGES = 'mutation ImportPages($c: ID!, $files: [Upload!]!, $n: Int!) { uploadPages(chapterId: $c, files: $files, expectedPageCount: $n) { id } }'
export const CHAPTER_PAGE_COUNT = 'query ChapterPageCount($id: ID!) { chapter(id: $id) { pageCount } }'
export const REORDER_PAGES = `mutation ReorderPages($c: ID!, $ids: [ID!]!) { reorderPages(chapterId: $c, pageIds: $ids) { ${PAGE} } }`
export const DELETE_PAGES = `mutation DeletePages($c: ID!, $ids: [ID!]!) { deletePages(chapterId: $c, pageIds: $ids) { ${PAGE} } }`

export const USERS = `query Users($filter: UserFilterInput, $after: String) {
  users(filter: $filter, first: 25, after: $after) { totalCount pageInfo { hasNextPage endCursor } nodes { ${USER_ROW} } }
  roles { key name }
}`
export const USER_DETAIL = `query UserDetail($id: ID!) {
  user(id: $id) {
    ${USER_ROW} permissions twoFactorEnabled
    sessions { id createdAt lastUsedAt userAgent ip }
    securityEvents(limit: 30) { id kind ip userAgent createdAt }
  }
  roles { key name }
}`
export const RESET_TWO_FACTOR = 'mutation ResetTwoFactor($id: ID!) { resetUserTwoFactor(userId: $id) }'
export const UPDATE_USER_STATUS = 'mutation UserStatus($id: ID!, $s: UserStatus!, $r: String) { updateUserStatus(userId: $id, status: $s, reason: $r) { id status } }'
export const REVOKE_USER_SESSIONS = 'mutation RevokeUserSessions($id: ID!) { revokeUserSessions(userId: $id) }'
export const ASSIGN_ROLE = 'mutation AssignRole($id: ID!, $role: String!) { assignRole(userId: $id, role: $role) { id roles } }'
export const REMOVE_ROLE = 'mutation RemoveRole($id: ID!, $role: String!) { removeRole(userId: $id, role: $role) { id roles } }'

export const ROLES = `query Roles { roles { ${ROLE} } permissions { key description } }`
export const CREATE_ROLE = `mutation CreateRole($key: String!, $i: RoleInput!) { createRole(key: $key, input: $i) { ${ROLE} } }`
export const UPDATE_ROLE = `mutation UpdateRole($id: ID!, $i: RoleInput!) { updateRole(id: $id, input: $i) { ${ROLE} } }`
export const DELETE_ROLE = 'mutation DeleteRole($id: ID!) { deleteRole(id: $id) }'

export const AUDIT_LOGS = `query Audit($filter: AuditFilterInput, $after: String) {
  auditLogs(filter: $filter, first: 50, after: $after) { totalCount pageInfo { hasNextPage endCursor } nodes { ${AUDIT} } }
}`

/** Quick search (Ctrl+K): a few works and accounts. */
export const QUICK_WORKS = `query QuickWorks($q: String!) {
  works(filter: { search: $q, publicationStatuses: [DRAFT, PUBLISHED, ARCHIVED] }, sort: UPDATED_DESC, first: 5) {
    nodes { id title type publicationStatus cover { ${IMAGE} } }
  }
}`
export const QUICK_USERS = `query QuickUsers($q: String!) {
  users(filter: { search: $q }, first: 5) { nodes { id username displayName email } }
}`

// ----- push messages and e-mails -----
export const DELIVERY_OVERVIEW = '{ deliveryOverview { pushAvailable emailAvailable browsers readers totals { channel status count } } }'
export const DELIVERY_PROBLEMS = `query DeliveryProblems($after: String) {
  deliveryProblems(first: 50, after: $after) { totalCount pageInfo { hasNextPage endCursor } nodes { id userId username channel status attempts error createdAt nextAttemptAt } }
}`
export const RETRY_DELIVERY = 'mutation RetryDelivery($id: ID!) { retryDelivery(id: $id) }'
export const SEND_TEST_EMAIL = 'mutation SendTestEmail { sendTestEmail }'

// ----- subscriptions -----
export const BILLING = `query Billing {
  billingTotals { subscribers courtesies renewing sales receivedCents refundedCents refunding coins coinsUsed }
  offer { open test }
}`
export const SALES = `query Sales($s: OrderStatus, $q: String, $after: String) {
  sales(status: $s, search: $q, first: 50, after: $after) {
    totalCount pageInfo { hasNextPage endCursor }
    nodes { username payment refundReason order { id planName days priceCents status isRenewal paidAt refundedAt } }
  }
}`
export const REFUND_ORDER = 'mutation RefundOrder($id: ID!, $r: String!) { refundOrder(id: $id, reason: $r) { id status } }'
export const PLANS = 'query Plans { plans { id name days priceCents isActive } }'
export const SAVE_PLAN = 'mutation SavePlan($i: PlanInput!) { savePlan(input: $i) { id } }'
export const COURTESIES = 'query Courtesies { courtesies { id userId username note grantedBy startsAt endsAt } }'
export const GRANT_COURTESY = 'mutation GrantCourtesy($u: String!, $d: Int!, $n: String!) { grantCourtesy(username: $u, days: $d, note: $n) }'
export const END_COURTESY = 'mutation EndCourtesy($id: ID!) { endCourtesy(id: $id) }'
export const SITE_PARTS = 'query SiteParts { siteParts { sales donations canCharge canDonate } }'
export const BILLING_SETTINGS = 'query BillingSettings { billingSettings { salesEnabled donationsEnabled seller { name document address email } } }'
export const SAVE_BILLING_SETTINGS = 'mutation SaveBillingSettings($i: BillingSettingsInput!) { saveBillingSettings(input: $i) { salesEnabled } }'
export const COIN_PACKAGES = 'query CoinPackages { coinPackages { id name coins priceCents isActive } }'
export const SAVE_COIN_PACKAGE = 'mutation SaveCoinPackage($i: CoinPackageInput!) { saveCoinPackage(input: $i) { id } }'
export const READER_COINS = `query ReaderCoins($u: String!, $after: String) {
  readerCoins(username: $u, first: 20, after: $after) {
    balance { total bought given }
    entries {
      totalCount pageInfo { hasNextPage endCursor }
      nodes { id kind coins note createdAt item displayNumber workTitle madeBy }
    }
  }
}`
export const ADJUST_COINS = 'mutation AdjustCoins($u: String!, $c: Int!, $n: String!) { adjustCoins(username: $u, coins: $c, note: $n) { total } }'
export const MOST_OPENED = 'query MostOpened { mostOpenedChapters { chapterId workId workTitle displayNumber times coins } }'
export const PAID_CHAPTERS = 'query PaidChapters($id: ID!) { paidChapters(workId: $id) { days coins } }'
export const SET_PAID_CHAPTERS = 'mutation SetPaidChapters($id: ID!, $i: PaidChaptersInput) { setPaidChapters(workId: $id, input: $i) }'
export const HOLD_CHAPTERS = 'mutation HoldChapters($id: ID!, $c: [ID!]!) { holdChapters(workId: $id, chapterIds: $c) }'
export const DOWNLOADS_ALLOWED = 'query DownloadsAllowed($w: ID!) { downloadsAllowed(workId: $w) }'
export const SET_DOWNLOADS_ALLOWED = 'mutation SetDownloadsAllowed($w: ID!, $a: Boolean!) { setDownloadsAllowed(workId: $w, allowed: $a) }'
export const FREE_CHAPTER = 'mutation FreeChapter($id: ID!) { freeChapter(id: $id) }'

// ----- copyright ---------------------------------------------------------------
const CLAIM = 'id number claimant email role holder workId workTitle chapters chapterCount proof status createdAt dueAt decidedAt answer answeredAt contest contested'
export const COPYRIGHT_CLAIMS = `query CopyrightClaims($s: CopyrightClaimStatus, $after: String) {
  copyrightClaims(status: $s, first: 20, after: $after) { totalCount pageInfo { hasNextPage endCursor } nodes { ${CLAIM} } }
}`
export const DECIDE_CLAIM = 'mutation DecideClaim($id: ID!, $d: Boolean!, $a: String!) { decideCopyrightClaim(id: $id, takeDown: $d, answer: $a) { id } }'
export const SETTLE_CLAIM = 'mutation SettleClaim($id: ID!, $b: Boolean!, $a: String!) { settleCopyrightClaim(id: $id, bringBack: $b, answer: $a) { id } }'
export const RESEND_CLAIM_ANSWER = 'mutation ResendClaimAnswer($id: ID!) { resendClaimAnswer(id: $id) { answeredAt } }'
export const TAKEDOWNS = 'query Takedowns($w: ID!) { takedowns(workId: $w) { id number chapters decidedAt contest contestedAt contestAnswer } }'
export const CONTEST_TAKEDOWN = 'mutation ContestTakedown($id: ID!, $t: String!) { contestTakedown(id: $id, text: $t) { id } }'

const PAGE_TEXT = 'body updatedAt'
export const SITE_PAGES = `query SitePages { ABOUT: sitePage(page: ABOUT) { ${PAGE_TEXT} } TERMS: sitePage(page: TERMS) { ${PAGE_TEXT} } PRIVACY: sitePage(page: PRIVACY) { ${PAGE_TEXT} } COPYRIGHT: sitePage(page: COPYRIGHT) { ${PAGE_TEXT} } }`
export const SAVE_SITE_PAGE = `mutation SaveSitePage($p: SitePage!, $b: String) { saveSitePage(page: $p, body: $b) { ${PAGE_TEXT} } }`

// ----- groups that translate -----
const GROUP_ROW = 'id slug name status workCount chapterCount'
const GROUP_FULL = `${GROUP_ROW} description links { label url } donationUrl statusNote takedowns logo { url width height }`
export const GROUPS = `query Groups($q: String!, $s: GroupStatus!, $after: String) {
  groups(search: $q, status: $s, first: 50, after: $after) { totalCount pageInfo { hasNextPage endCursor } nodes { ${GROUP_ROW} } }
}`
export const GROUP_NAMES = 'query GroupNames($after: String) { groups(first: 100, after: $after) { totalCount pageInfo { hasNextPage endCursor } nodes { id name } } }'
export const GROUP = `query Group($id: ID!) { group(id: $id) { ${GROUP_FULL} } }`
export const SAVE_GROUP = `mutation SaveGroup($id: ID, $i: GroupInput!) { saveGroup(id: $id, input: $i) { ${GROUP_FULL} } }`
export const SET_GROUP_STATUS = `mutation SetGroupStatus($id: ID!, $s: GroupStatus!, $n: String!) { setGroupStatus(id: $id, status: $s, note: $n) { ${GROUP_FULL} } }`
export const SET_GROUP_LOGO = `mutation SetGroupLogo($id: ID!, $f: Upload) { setGroupLogo(id: $id, file: $f) { ${GROUP_FULL} } }`
const TEAM = 'team { userId username displayName role joinedAt shown twoFactor }'
const ASSIGNED = `assignedWorks { id title publicationStatus cover { ${IMAGE} } }`
export const GROUP_TEAM = `query GroupTeam($id: ID!) { group(id: $id) { id ${TEAM} } }`
export const GROUP_WORKS = `query GroupWorks($id: ID!) { group(id: $id) { id ${ASSIGNED} } }`
export const ASSIGN_GROUP_WORKS = `mutation AssignGroupWorks($id: ID!, $w: [ID!]!, $on: Boolean!) { assignGroupWorks(id: $id, workIds: $w, assigned: $on) { id ${ASSIGNED} } }`
export const INVITE_TO_GROUP = `mutation InviteToGroup($id: ID!, $u: String!, $r: GroupRole!) { inviteToGroup(id: $id, username: $u, role: $r) { id ${TEAM} } }`
export const SET_GROUP_ROLE = `mutation SetGroupRole($id: ID!, $u: ID!, $r: GroupRole!) { setGroupRole(id: $id, userId: $u, role: $r) { id ${TEAM} } }`
export const REMOVE_FROM_GROUP = 'mutation RemoveFromGroup($id: ID!, $u: ID) { removeFromGroup(id: $id, userId: $u) }'
export const CREDIT_CHAPTERS = 'mutation CreditChapters($c: [ID!]!, $g: [ID!]!) { creditChapters(chapterIds: $c, groupIds: $g) { id } }'

const LIMITS = 'limits { trusted maxMegabytes usedMegabytes maxChaptersDay chaptersToday }'
const SUGGESTION = 'id title link note status answer workId createdAt'
export const GROUP_LIMITS = `query GroupLimits($id: ID!) { group(id: $id) { id ${LIMITS} } }`
export const SET_GROUP_LIMITS = `mutation SetGroupLimits($id: ID!, $t: Boolean!, $mb: Int!, $n: Int!) { setGroupLimits(id: $id, trusted: $t, maxMegabytes: $mb, maxChaptersDay: $n) { id ${LIMITS} } }`
export const GROUP_DECLARATION = 'query GroupDeclaration { groupDeclaration }'
export const SUBMIT_CHAPTER = 'mutation SubmitChapter($id: ID!, $a: Boolean!, $at: DateTime) { submitChapter(id: $id, authorized: $a, at: $at) { id } }'
export const WITHDRAW_CHAPTER = 'mutation WithdrawChapter($id: ID!) { withdrawChapter(id: $id) { id } }'
export const REVIEW_CHAPTER = 'mutation ReviewChapter($id: ID!, $a: Boolean!, $n: String!) { reviewChapter(id: $id, approve: $a, note: $n) { id } }'
export const CHAPTERS_TO_REVIEW = `query ChaptersToReview($after: String) {
  chaptersToReview(first: 30, after: $after) {
    totalCount pageInfo { hasNextPage endCursor }
    nodes { publishAt submittedAt submittedBy group { id name } chapter { id displayNumber title pageCount work { id title } } }
  }
}`
export const GROUP_SUGGESTIONS = `query GroupSuggestions($id: ID!) { group(id: $id) { id suggestions { ${SUGGESTION} } } }`
export const SUGGEST_WORK = `mutation SuggestWork($id: ID!, $t: String!, $l: String!, $n: String!) { suggestWork(id: $id, title: $t, link: $l, note: $n) { id } }`
export const WORK_SUGGESTIONS = `query WorkSuggestions { workSuggestions { ${SUGGESTION} group { id name } } }`
export const ANSWER_WORK_SUGGESTION = 'mutation AnswerWorkSuggestion($id: ID!, $w: ID, $a: String!) { answerWorkSuggestion(id: $id, workId: $w, answer: $a) { id } }'
export const GROUP_STATS = `query GroupStats($id: ID!, $d: Int!) {
  group(id: $id) { id stats(days: $d) { days { day reads finishes } chapters { chapterId workTitle displayNumber title reads finishes } } }
}`
export const GROUP_REQUESTS = 'query GroupRequests { siteParts { groupRequests } groupRequests { id name link note username createdAt } }'
export const OPEN_GROUP_REQUESTS = 'mutation OpenGroupRequests($o: Boolean!) { openGroupRequests(open: $o) }'
export const ANSWER_GROUP_REQUEST = 'mutation AnswerGroupRequest($id: ID!, $y: Boolean!, $a: String!) { answerGroupRequest(id: $id, accept: $y, answer: $a) { id } }'
export const GROUP_REPORTS = 'query GroupReports { groupsTakenDownAgain { id name takedowns } groupReports { reason details createdAt group { id name } } }'
export const CLOSE_GROUP_REPORTS = 'mutation CloseGroupReports($id: ID!) { closeGroupReports(id: $id) }'
