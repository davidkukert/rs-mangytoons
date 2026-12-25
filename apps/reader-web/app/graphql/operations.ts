/** GraphQL documents used by the reader. */

const IMAGE = 'url width height variants { url width }'
const CHAPTER_REF = 'id displayNumber title'
const WORK_CARD = `id slug title type status ratingAverage cover { ${IMAGE} } latestChapter { ${CHAPTER_REF} publishedAt }`
const USER = 'id email username displayName roles createdAt'
const AUTH = `accessToken refreshToken accessTokenExpiresAt refreshTokenExpiresAt user { ${USER} }`

export const HOME = `query Home($signedIn: Boolean!) {
  featured: featuredWorks { ${WORK_CARD} synopsis genres { id slug name } chapters(first: 1) { nodes { id } } }
  genres { id slug name }
  latest: works(sort: LATEST_CHAPTER, first: 12) { nodes { ${WORK_CARD} } }
  popular: works(sort: POPULAR, first: 12) { nodes { ${WORK_CARD} } }
  soon: releaseCalendar(days: 7) { scheduledAt }
  recommendations(limit: 12) @include(if: $signedIn) { wasRead because { title } work { ${WORK_CARD} } }
  continueReading(limit: 8) @include(if: $signedIn) {
    pageNumber completed
    chapter { ${CHAPTER_REF} pageCount next { ${CHAPTER_REF} } }
    work { ${WORK_CARD} }
  }
}`

/** Collections of the home page (apart from HOME: together they would exceed the complexity limit). */
export const HOME_COLLECTIONS = `query HomeCollections { collections(first: 6) { id slug title works(first: 12) { ${WORK_CARD} } } }`
export const COLLECTION = `query Collection($slug: String!) {
  collection(slug: $slug) { id slug title description credit workCount works(first: 100) { ${WORK_CARD} } }
}`
const AD_IMAGE = '{ url width height }'
export const AD = `query AdPlace($p: AdPosition!, $w: String, $a: Boolean!) { adPlace(position: $p, workSlug: $w, app: $a) { ad { id altText linkUrl image ${AD_IMAGE} mobileImage ${AD_IMAGE} } network { client slot } banner { phone { key width height } wide { key width height } } } }`
export const COUNT_READING = 'mutation CountReading($c: ID!, $f: Boolean!) { countReading(chapterId: $c, finished: $f) }'
export const COUNT_AD = 'mutation CountAd($i: ID!, $p: AdPosition!, $e: AdEvent!) { countAd(id: $i, position: $p, event: $e) }'
export const ANNOUNCEMENTS = 'query Announcements { announcements { id message tone linkUrl linkLabel endsAt } }'

/** Works of one genre (the home page's genre spotlight). */
export const GENRE_WORKS = `query GenreWorks($genre: ID!) {
  works(filter: { genreIds: [$genre] }, sort: POPULAR, first: 12) { totalCount nodes { ${WORK_CARD} } }
}`

export const CATALOG = `query Catalog($filter: WorkFilterInput, $sort: WorkSort!, $after: String) {
  works(filter: $filter, sort: $sort, first: 24, after: $after) {
    totalCount pageInfo { hasNextPage endCursor } nodes { ${WORK_CARD} }
  }
}`

export const SEARCH_SUGGESTIONS = `query SearchSuggestions($q: String!) {
  works(filter: { search: $q }, sort: POPULAR, first: 6) { totalCount nodes { id slug title type cover { ${IMAGE} } } }
}`

export const TAXONOMIES = `query Taxonomies { genres { id slug name } tags { id slug name } groups(first: 100) { nodes { id name } } }`

/** Name of the author/artist in the catalog's "by creator" filter. */
export const CREATOR_NAME = `query CreatorName($id: ID!) { creator(id: $id) { id name } }`

export const WORK_DETAIL = `query WorkDetail($slug: String!) {
  work(slug: $slug) {
    ${WORK_CARD}
    altTitles synopsis releaseYear contentRating readingDirection originalLanguage chapterCount favoriteCount ratingCount
    genres { id slug name } categories { id slug name } tags { id slug name }
    authors { id name } artists { id name }
    volumes { id number title }
    sources { source url }
    nextRelease { displayNumber scheduledAt paid freeAt }
    viewer { inLibrary libraryStatus isFavorite notificationsMuted rating canRate progress { pageNumber completed chapter { ${CHAPTER_REF} next { ${CHAPTER_REF} } } } }
  }
}`

export const CALENDAR = `query Calendar { releaseCalendar(days: 7) { displayNumber scheduledAt paid freeAt work { ${WORK_CARD} } } }`

export const WORK_CHAPTERS = `query WorkChapters($id: ID!, $after: String, $descending: Boolean!) {
  work(id: $id) {
    chapters(first: 50, after: $after, descending: $descending) {
      totalCount pageInfo { hasNextPage endCursor }
      nodes { ${CHAPTER_REF} number volumeId pageCount publishedAt paid locked coins freeAt groups { name } readState { pageNumber completed } }
    }
  }
}`

export const FIRST_CHAPTER = `query FirstChapter($id: ID!) { work(id: $id) { chapters(first: 1) { nodes { id } } } }`

export const READER_CHAPTER = `query ReaderChapter($id: ID!) {
  chapter(id: $id) {
    ${CHAPTER_REF} pageCount freeAt locked coins groups { slug name }
    pages { number image { ${IMAGE} } }
    readState { pageNumber completed }
    previous { ${CHAPTER_REF} }
    next { ${CHAPTER_REF} }
    work { id slug title readingDirection cover { ${IMAGE} } }
  }
}`

export const APP_MIN_VERSION = 'query AppMinVersion { appMinVersion }'

// ----- offline reading -----
export const CAN_DOWNLOAD = 'query CanDownload($w: ID!) { canDownload(workId: $w) }'
export const CHECK_DOWNLOADS = 'query CheckDownloads($ids: [ID!]!) { checkDownloads(chapterIds: $ids) { accessUntil allowed } }'

// ----- paid access -----
const PLAN = 'id name days priceCents isActive'
const ORDER = 'id planName days coins priceCents status isRenewal checkoutUrl createdAt paidAt canRegret'
export const OFFER = `query Offer { offer { open test regretDays plans { ${PLAN} } packages { id name coins priceCents } seller { name document address email } } }`
export const MY_SUBSCRIPTION = `query MySubscription { mySubscription { accessUntil renewal { ${PLAN} } orders { ${ORDER} } } }`
export const BUY = `mutation Buy($p: ID!, $r: Boolean!, $t: Boolean!) { buy(planId: $p, renew: $r, acceptsTerms: $t) { ${ORDER} } }`
export const BUY_COINS = `mutation BuyCoins($p: ID!, $t: Boolean!) { buyCoins(packageId: $p, acceptsTerms: $t) { ${ORDER} } }`
export const MY_COINS = `query MyCoins { myCoins { balance { total bought given } orders { ${ORDER} } } }`
export const MY_BALANCE = 'query MyBalance { myCoins { balance { total } } }'
export const MY_COIN_ENTRIES = `query MyCoinEntries($after: String) {
  myCoinEntries(first: 20, after: $after) {
    totalCount pageInfo { hasNextPage endCursor }
    nodes { id kind coins note createdAt item displayNumber workTitle }
  }
}`
export const UNLOCK_CHAPTER = 'mutation UnlockChapter($id: ID!, $c: Int!) { unlockChapter(id: $id, coins: $c) { balance { total } } }'
export const CHECK_ORDER = `mutation CheckOrder($id: ID!) { checkOrder(id: $id) { ${ORDER} } }`
export const REGRET_ORDER = `mutation RegretOrder($id: ID!) { regretOrder(id: $id) { ${ORDER} } }`
export const SET_RENEWAL = 'mutation SetRenewal($p: ID) { setRenewal(planId: $p) }'

export const UPDATE_PROGRESS = `mutation UpdateProgress($i: ReadingProgressInput!) {
  updateReadingProgress(input: $i) { applied progress { pageNumber completed chapter { id } } }
}`

export const SET_LIBRARY = `mutation SetLibrary($w: ID!, $s: LibraryStatus!) { setLibraryStatus(workId: $w, status: $s) { status } }`
export const REMOVE_LIBRARY = `mutation RemoveLibrary($w: ID!) { removeFromLibrary(workId: $w) }`
export const ADD_FAVORITE = `mutation AddFavorite($w: ID!) { addFavorite(workId: $w) { createdAt } }`
export const REMOVE_FAVORITE = `mutation RemoveFavorite($w: ID!) { removeFavorite(workId: $w) }`

const RATING = 'id ratingAverage ratingCount viewer { rating canRate }'
export const RATE_WORK = `mutation RateWork($w: ID!, $s: Int!) { work: rateWork(workId: $w, score: $s) { ${RATING} } }`
export const REMOVE_RATING = `mutation RemoveRating($w: ID!) { work: removeRating(workId: $w) { ${RATING} } }`

export const SET_MUTED = `mutation SetMuted($w: ID!, $m: Boolean!) { setWorkMuted(workId: $w, muted: $m) }`

export const REPORT_PROBLEM = 'mutation ReportProblem($i: ReportInput!) { reportProblem(input: $i) { id } }'

// ----- comments -----
const COMMENT_FIELDS = 'id state body author spoiler createdAt editedAt replyCount mine reported blocked authorProfileId'
export const COMMENT_SPACE = 'query CommentSpace($chapterId: ID, $listId: ID) { commentSpace(chapterId: $chapterId, listId: $listId) { enabled count suspension { until } } }'
export const COMMENTS = `query Comments($chapterId: ID, $listId: ID, $after: String) {
  comments(chapterId: $chapterId, listId: $listId, first: 20, after: $after) { totalCount pageInfo { hasNextPage endCursor } nodes { ${COMMENT_FIELDS} } }
}`
export const COMMENT = `query Comment($id: ID!) { comment(id: $id) { ${COMMENT_FIELDS} } }`
export const COMMENT_REPLIES = `query CommentReplies($id: ID!, $after: String) {
  commentReplies(commentId: $id, first: 20, after: $after) { totalCount pageInfo { hasNextPage endCursor } nodes { ${COMMENT_FIELDS} } }
}`
export const ADD_COMMENT = `mutation AddComment($i: CommentInput!) { addComment(input: $i) { ${COMMENT_FIELDS} } }`
export const EDIT_COMMENT = `mutation EditComment($id: ID!, $body: String!, $spoiler: Boolean!) { editComment(id: $id, body: $body, spoiler: $spoiler) { ${COMMENT_FIELDS} } }`
export const DELETE_COMMENT = 'mutation DeleteComment($id: ID!) { deleteComment(id: $id) }'
export const REPORT_COMMENT = 'mutation ReportComment($id: ID!, $reason: CommentReason!) { reportComment(id: $id, reason: $reason) }'

export const UNREAD_NOTIFICATIONS = `query UnreadNotifications { unreadNotificationCount }`
export const MY_NOTIFICATIONS = `query MyNotifications($first: Int!, $after: String) {
  unreadNotificationCount
  myNotifications(first: $first, after: $after) {
    totalCount pageInfo { hasNextPage endCursor }
    nodes { id kind createdAt readAt chapter { ${CHAPTER_REF} number } work { id slug title cover { ${IMAGE} } } list { id title } subject note group { name } commentId actor }
  }
}`
export const MARK_NOTIFICATIONS = `mutation MarkNotifications($ids: [ID!]!) { markNotificationsRead(ids: $ids) }`
export const MARK_ALL_NOTIFICATIONS = `mutation MarkAllNotifications { markAllNotificationsRead }`

export const MY_LIBRARY = `query MyLibrary($status: LibraryStatus, $sort: LibrarySort, $after: String) {
  myLibrary(status: $status, sort: $sort, first: 24, after: $after) {
    totalCount pageInfo { hasNextPage endCursor }
    nodes { status updatedAt work { ${WORK_CARD} viewer { progress { pageNumber completed chapter { ${CHAPTER_REF} pageCount } } } } }
  }
}`

/** Counts for the library sections and status filters. */
export const LIBRARY_COUNTS = `query LibraryCounts {
  myReadingStats { favorites library { total reading planToRead completed onHold dropped } }
  myReadingHistory(first: 1) { totalCount }
  myLists { id }
}`

export const MY_FAVORITES = `query MyFavorites($after: String) {
  myFavorites(first: 24, after: $after) {
    totalCount pageInfo { hasNextPage endCursor } nodes { createdAt work { ${WORK_CARD} } }
  }
}`

export const MY_HISTORY = `query MyHistory($after: String) {
  myReadingHistory(first: 30, after: $after) {
    totalCount pageInfo { hasNextPage endCursor }
    nodes { pageNumber completed lastReadAt chapter { ${CHAPTER_REF} pageCount } work { id slug title cover { ${IMAGE} } } }
  }
}`

export const CLEAR_HISTORY = `mutation ClearHistory { clearReadingHistory }`

export const ME = `query Me { me { ${USER} } }`
export const LOGIN = `mutation Login($i: LoginInput!) { login(input: $i) { ${AUTH} } }`
export const REGISTER = `mutation Register($i: RegisterInputGql!) { register(input: $i) { ${AUTH} } }`
export const LOGOUT = `mutation Logout { logout }`
export const MY_DATA = 'query MyData { myData }'
export const DELETE_ACCOUNT = 'mutation DeleteAccount($p: String!) { deleteAccount(password: $p) }'
export const LOGOUT_ALL = `mutation LogoutAll { logoutAll }`
export const REQUEST_RESET = `mutation RequestReset($email: String!) { requestPasswordReset(email: $email) }`
export const RESET_PASSWORD = `mutation ResetPassword($token: String!, $password: String!) { resetPassword(token: $token, newPassword: $password) }`
export const CHANGE_PASSWORD = `mutation ChangePassword($current: String!, $next: String!) { changePassword(currentPassword: $current, newPassword: $next) }`
export const SUGGESTIONS_ON = 'query SuggestionsOn { me { recommendationsEnabled } }'
export const SET_SUGGESTIONS = 'mutation SetSuggestions($e: Boolean!) { setRecommendations(enabled: $e) }'
export const UPDATE_PROFILE = `mutation UpdateProfile($name: String!) { updateProfile(input: { displayName: $name }) { ${USER} } }`

export const SET_NOTIFICATION_PREFERENCE = 'mutation SetNotificationPreference($t: NotificationTopic!, $c: NotificationChannel!, $e: Boolean!) { setNotificationPreference(topic: $t, channel: $c, enabled: $e) }'
const DELIVERY_FIELDS = 'pushPublicKey pushHere emailAvailable emailConfirmed'
export const DELIVERY_OPTIONS = `query DeliveryOptions { deliveryOptions { ${DELIVERY_FIELDS} } }`
export const NOTICE_SETTINGS = `query NoticeSettings { notificationPreferences { topic channel enabled } deliveryOptions { ${DELIVERY_FIELDS} } }`
export const SAVE_PUSH_BROWSER = 'mutation SavePushBrowser($i: PushBrowserInput!) { savePushBrowser(input: $i) }'
export const REMOVE_PUSH_BROWSER = 'mutation RemovePushBrowser { removePushBrowser }'
export const SEND_EMAIL_CONFIRMATION = 'mutation SendEmailConfirmation { sendEmailConfirmation }'
export const CONFIRM_EMAIL = 'mutation ConfirmEmail($t: String!) { ok: confirmEmail(token: $t) }'
export const UNSUBSCRIBE_EMAILS = 'mutation UnsubscribeEmails($t: String!) { ok: unsubscribeEmails(token: $t) }'
export const PROFILE = `query Profile {
  mySessions { id createdAt lastUsedAt userAgent ip current }
  myReadingStats {
    chaptersCompleted chaptersStarted worksStarted pagesRead favorites activeDaysLast30 lastReadAt
    library { total reading planToRead completed onHold dropped }
  }
}`
export const REVOKE_SESSION = `mutation RevokeSession($id: ID!) { revokeSession(id: $id) }`

// ----- the reader's lists --------------------------------------------------------------
const LIST_CARD = `id title description state updatedAt workCount owner previews { id title cover { ${IMAGE} } }`
export const MY_LISTS = `query MyLists { myLists { ${LIST_CARD} } mySharedLists { ${LIST_CARD} } }`
export const READING_LIST = `query ReadingList($id: ID!, $after: String) {
  publicListsEnabled
  readingList(id: $id) {
    id title description state mine canEdit members { id name me } inviteExpiresAt commentsEnabled owner ownerProfileId reported liked likeCount
    works(first: 50, after: $after) { totalCount pageInfo { hasNextPage endCursor } nodes { ${WORK_CARD} } }
  }
}`
export const LISTS_FOR_WORK = `query ListsForWork($w: ID!) { myLists { id title workCount } mySharedLists { id title workCount } myListsWith(workId: $w) }`
export const SAVE_LIST = `mutation SaveList($id: ID, $t: String!, $d: String!) { saveList(id: $id, title: $t, description: $d) { id title description state } }`
export const SET_LIST_PUBLIC = `mutation SetListPublic($id: ID!, $p: Boolean!) { setListPublic(id: $id, public: $p) { state } }`
export const SET_LIST_LIKED = `mutation SetListLiked($id: ID!, $l: Boolean!) { setListLiked(id: $id, liked: $l) { liked likeCount } }`
export const REPORT_LIST = `mutation ReportList($id: ID!, $r: CommentReason!) { reportList(id: $id, reason: $r) }`
export const DELETE_LIST = `mutation DeleteList($id: ID!) { deleteList(id: $id) }`
export const SET_WORK_IN_LIST = `mutation SetWorkInList($l: ID!, $w: ID!, $p: Boolean!) { setWorkInList(listId: $l, workId: $w, present: $p) { workCount } }`
export const REORDER_LIST = `mutation ReorderList($id: ID!, $w: [ID!]!) { reorderList(id: $id, workIds: $w) { id } }`
export const CREATE_LIST_INVITE = 'mutation CreateListInvite($id: ID!) { createListInvite(id: $id) { token expiresAt } }'
export const CANCEL_LIST_INVITE = 'mutation CancelListInvite($id: ID!) { cancelListInvite(id: $id) }'
export const LIST_INVITATION = 'query ListInvitation($t: String!) { listInvitation(token: $t) { listId title owner joined } }'
export const JOIN_LIST = 'mutation JoinList($t: String!) { joinList(token: $t) { id } }'
export const REMOVE_LIST_MEMBER = 'mutation RemoveListMember($id: ID!) { removeListMember(id: $id) }'
export const SET_LIST_COMMENTS = 'mutation SetListComments($id: ID!, $e: Boolean!) { setListComments(id: $id, enabled: $e) { commentsEnabled } }'

// ----- public profiles, following and blocking -------------------------------------------
const MY_PROFILE_FIELDS = 'id state isPublic bio showLists showSince followerCount'
export const MY_PROFILE = `query MyProfile { myProfile { ${MY_PROFILE_FIELDS} } }`
export const SAVE_PROFILE = `mutation SaveProfile($i: SaveProfileInput!) { saveProfile(input: $i) { ${MY_PROFILE_FIELDS} } }`
export const PUBLIC_PROFILE = 'query PublicProfile($id: ID!) { profile(id: $id) { id name bio since followerCount showsLists mine listed following blocked reported } }'
export const MY_FOLLOWING = 'query MyFollowing($after: String) { myFollowing(first: 50, after: $after) { totalCount pageInfo { hasNextPage endCursor } nodes { id name } } }'
export const MY_BLOCKS = 'query MyBlocks { myBlocks { id name } }'
export const SET_FOLLOWING = 'mutation SetFollowing($p: ID!, $f: Boolean!) { setFollowing(profileId: $p, following: $f) { following followerCount } }'
export const SET_BLOCKED = 'mutation SetBlocked($p: PersonInput!, $b: Boolean!) { setBlocked(person: $p, blocked: $b) }'
export const UNBLOCK = 'mutation Unblock($id: ID!) { unblock(id: $id) }'
export const REPORT_PROFILE = 'mutation ReportProfile($id: ID!, $r: CommentReason!) { reportProfile(id: $id, reason: $r) }'

// ----- collections and public lists ------------------------------------------------------
const PUBLIC_LIST = `id title owner workCount likeCount previews { id title cover { ${IMAGE} } }`
/** Up to 50 collections: only what the covers need, to stay under the complexity limit. */
export const TEAM_COLLECTIONS = `query TeamCollections {
  publicListsEnabled
  collections(first: 50) { id slug title workCount works(first: 4) { id title cover { url width variants { url width } } } }
}`
export const PUBLIC_LISTS = `query PublicLists($q: String, $s: PublicListSort!, $after: String) {
  publicLists(search: $q, sort: $s, first: 24, after: $after) { totalCount pageInfo { hasNextPage endCursor } nodes { ${PUBLIC_LIST} } }
}`
export const PROFILE_LISTS = `query ProfileLists($id: ID!, $after: String) {
  profile(id: $id) { lists(first: 24, after: $after) { totalCount pageInfo { hasNextPage endCursor } nodes { ${PUBLIC_LIST} } } }
}`
export const MY_LIKED_LISTS = `query MyLikedLists($after: String) {
  myLikedLists(first: 24, after: $after) { totalCount pageInfo { hasNextPage endCursor } nodes { ${PUBLIC_LIST} } }
}`
export const APPEARS_IN = `query AppearsIn($w: ID!) {
  collections(workId: $w, first: 4) { id slug title }
  publicLists(workId: $w, sort: MOST_LIKED, first: 4) { nodes { id title owner } }
}`

// ----- copyright ---------------------------------------------------------------
export const CLAIM_COPYRIGHT = 'mutation ClaimCopyright($i: CopyrightClaimInput!) { claimCopyright(input: $i) }'
export const CONFIRM_CLAIM = 'mutation ConfirmClaim($t: String!) { confirmCopyrightClaim(token: $t) { number dueAt } }'

export const SITE_PARTS = 'query SiteParts { siteParts { sales donations donationsTest groups groupRequests } }'
export const START_DONATION = 'mutation StartDonation($c: Int!) { startDonation(amountCents: $c) { reference url } }'
export const DONATION_PAID = 'query DonationPaid($r: String!) { donationPaid(reference: $r) }'
export const SITE_PAGE = 'query SitePage($p: SitePage!) { sitePage(page: $p) { body updatedAt } }'

// ----- translation groups -----
export const MY_GROUPS = 'query MyGroups { me { groups { role joinedAt shown ready group { id name status } } } }'
export const ANSWER_GROUP_INVITE = 'mutation AnswerGroupInvite($id: ID!, $a: Boolean!) { answerGroupInvite(id: $id, accept: $a) }'
export const SHOW_IN_GROUP = 'mutation ShowInGroup($id: ID!, $s: Boolean!) { showInGroup(id: $id, shown: $s) }'
export const LEAVE_GROUP = 'mutation LeaveGroup($id: ID!) { removeFromGroup(id: $id) }'
const GROUP_CARD = `id slug name status workCount chapterCount logo { ${IMAGE} }`
export const GROUPS = `query Groups($q: String!, $f: Boolean!, $after: String) {
  groups(search: $q, followed: $f, first: 30, after: $after) { totalCount pageInfo { hasNextPage endCursor } nodes { ${GROUP_CARD} } }
}`
export const GROUP = `query Group($slug: String!) {
  group(slug: $slug) { ${GROUP_CARD} description links { label url } donationUrl followerCount following people { displayName role } }
}`
export const GROUP_CHAPTERS = `query GroupChapters($slug: String!, $after: String) {
  group(slug: $slug) {
    chapters(first: 20, after: $after) { totalCount pageInfo { hasNextPage endCursor } nodes { ${CHAPTER_REF} publishedAt work { title slug cover { ${IMAGE} } } } }
  }
}`
export const FOLLOW_GROUP = 'mutation FollowGroup($id: ID!, $f: Boolean!) { followGroup(id: $id, follow: $f) { followerCount following } }'
export const REPORT_GROUP = 'mutation ReportGroup($id: ID!, $r: GroupReason!, $d: String!) { reportGroup(id: $id, reason: $r, details: $d) }'
export const MY_GROUP_REQUEST = 'query MyGroupRequest { siteParts { groupRequests } myGroupRequest { name status answer createdAt } }'
export const REQUEST_GROUP = 'mutation RequestGroup($n: String!, $l: String!, $t: String!) { requestGroup(name: $n, link: $l, note: $t) { name status answer createdAt } }'
