<script setup lang="ts">
import { Bell, BellOff, BookmarkCheck, BookmarkPlus, CalendarDays, Heart, ListPlus, Share2, Star } from 'lucide-vue-next'
import { ADD_FAVORITE, FIRST_CHAPTER, GENRE_WORKS, REMOVE_FAVORITE, REMOVE_LIBRARY, SET_LIBRARY, SET_MUTED, WORK_DETAIL } from '~/graphql/operations'
import { releaseDate, releaseIn } from '~/utils/calendar'
import { resumeTarget, type ChapterRef, type LibraryStatus, type WorkCard, type WorkDetail, type WorkRating } from '~/graphql/types'

const api = useApi()
const route = useRoute()
const { signedIn } = useSession()
const slug = computed(() => String(route.params.slug))

const { adFor } = useAds()
const { loaded } = useAdNetwork()
const detail = useAsync(async () => {
  const [d, promo] = await Promise.all([api.request<{ work: WorkDetail | null }>(WORK_DETAIL, { slug: slug.value }), adFor('WORK', slug.value)])
  // works for adults show nothing to who only reads the HTML: this page isn't drawn
  if (import.meta.server && d.work?.contentRating === 'MATURE') throw new Error('not drawn here')
  return { ...d, promo }
}, { watch: [slug, signedIn], key: `work:${slug.value}` })
const work = computed(() => detail.data.value?.work ?? null)
useHead(() => ({ title: work.value ? `${work.value.title} — Mangytoons` : 'Obra — Mangytoons' }))

// reading entry point: resume, or first chapter
const startTarget = ref<string | null>(null)
const resume = ref<ChapterRef | null>(null)
// the code of the ad network doesn't stay on works that aren't for everyone
watch(work, (w) => {
  if (w && w.contentRating !== 'SAFE' && loaded()) location.reload()
})
let startFailed = false
watch(work, async (w) => {
  startTarget.value = null
  resume.value = null
  if (!w || import.meta.server) return
  const target = resumeTarget(w.viewer?.progress)
  if (target) {
    startTarget.value = target.chapter.id
    resume.value = target.chapter
    return
  }
  await findStart(w.id)
}, { immediate: true })
async function findStart(id: string) {
  const d = await api.request<{ work: { chapters: { nodes: { id: string }[] } } }>(FIRST_CHAPTER, { id }).catch(() => null)
  startFailed = !d
  if (work.value?.id === id) startTarget.value = d?.work.chapters.nodes[0]?.id ?? null
}
useReturn(() => {
  if (startFailed && work.value) void findStart(work.value.id)
})

// library / favorite actions (optimistic, reverted on failure)
const actionError = ref<unknown>(null)
async function setLibrary(status: LibraryStatus | '') {
  const w = work.value
  if (!w?.viewer) return
  const before = { ...w.viewer }
  actionError.value = null
  w.viewer.inLibrary = !!status
  w.viewer.libraryStatus = status || null
  try {
    if (status) await api.request(SET_LIBRARY, { w: w.id, s: status })
    else await api.request(REMOVE_LIBRARY, { w: w.id })
  }
  catch (e) {
    Object.assign(w.viewer, before)
    actionError.value = e
  }
}
async function toggleFavorite() {
  const w = work.value
  if (!w?.viewer) return
  const fav = !w.viewer.isFavorite
  actionError.value = null
  w.viewer.isFavorite = fav
  w.favoriteCount += fav ? 1 : -1
  try {
    await api.request(fav ? ADD_FAVORITE : REMOVE_FAVORITE, { w: w.id })
  }
  catch (e) {
    w.viewer.isFavorite = !fav
    w.favoriteCount += fav ? -1 : 1
    actionError.value = e
  }
}

function onRated(r: WorkRating) {
  const w = work.value
  if (!w) return
  w.ratingAverage = r.ratingAverage
  w.ratingCount = r.ratingCount
  if (w.viewer && r.viewer) Object.assign(w.viewer, r.viewer)
}

const addingToList = ref(false)

// new chapters are announced to who reads or favorited the work
const mutable = computed(() => {
  const v = work.value?.viewer
  return !!v && (v.isFavorite || v.libraryStatus === 'READING' || v.notificationsMuted)
})
async function toggleMuted() {
  const w = work.value
  if (!w?.viewer) return
  const muted = !w.viewer.notificationsMuted
  actionError.value = null
  w.viewer.notificationsMuted = muted
  try {
    await api.request(SET_MUTED, { w: w.id, m: muted })
  }
  catch (e) {
    w.viewer.notificationsMuted = !muted
    actionError.value = e
  }
}

// header details
const STATUS_TONE: Record<string, UiTone | 'solid'> = { ONGOING: 'ok', COMPLETED: 'info', HIATUS: 'warn', CANCELLED: 'danger', UPCOMING: 'accent' }
/** public catalogs, credited as they ask */
const SOURCE_NAME: Record<string, string> = { ANILIST: 'AniList', MANGAUPDATES: 'MangaUpdates' }
const credits = computed(() => {
  const w = work.value
  if (!w) return []
  return [
    { label: w.authors.length > 1 ? 'Autoria' : 'Autor(a)', people: w.authors },
    { label: 'Arte', people: w.artists.filter(a => !w.authors.some(b => b.id === a.id)) },
  ].filter(g => g.people.length)
})

// synopsis: clamped to a few lines, with "read more" only when it overflows
const synopsisEl = ref<HTMLElement | null>(null)
const synopsisOpen = ref(false)
const synopsisClamped = ref(false)
function measureSynopsis() {
  const el = synopsisEl.value
  if (el && !synopsisOpen.value) synopsisClamped.value = el.scrollHeight > el.clientHeight + 1
}
watch([synopsisEl, () => work.value?.synopsis], () => nextTick(measureSynopsis))
onMounted(() => window.addEventListener('resize', measureSynopsis))
onBeforeUnmount(() => window.removeEventListener('resize', measureSynopsis))

// library menu
const libraryItems = computed<UiMenuEntry[]>(() => {
  const v = work.value?.viewer
  if (!v) return []
  const statuses = Object.entries(LIBRARY_STATUS_LABEL).map(([key, label], i) => ({
    label,
    checked: v.libraryStatus === key,
    heading: i === 0 ? 'Status na biblioteca' : undefined,
    onSelect: () => setLibrary(key as LibraryStatus),
  }))
  return v.inLibrary
    ? [...statuses, { label: 'Remover da biblioteca', danger: true, separated: true, onSelect: () => setLibrary('') }]
    : statuses
})

const share = useShare()

// similar works: the first of the work's genres (up to three) that has others
const similar = useAsync(async () => {
  const w = work.value
  if (!w) return null
  for (const g of w.genres.slice(0, 3)) {
    const d = await api.request<{ works: { nodes: WorkCard[] } }>(GENRE_WORKS, { genre: g.id })
    const others = d.works.nodes.filter(x => x.id !== w.id)
    if (others.length) return { genre: g, works: others }
  }
  return null
}, { watch: [() => work.value?.id] })
const similarWorks = computed(() => similar.data.value?.works ?? [])
</script>

<template>
  <StateBlock
    :pending="detail.pending.value && !work"
    :error="detail.error.value"
    :empty="!detail.pending.value && !work"
    @retry="detail.refresh"
  >
    <template #empty>
      <UiEmptyState
        title="Obra não encontrada"
        description="Ela pode ter sido removida ou ainda não foi publicada."
      >
        <UiButton to="/catalogo">
          Ir para o catálogo
        </UiButton>
      </UiEmptyState>
      <h1 class="sr-only">
        Obra não encontrada
      </h1>
    </template>
    <article
      v-if="work"
      class="work"
    >
      <header class="banner">
        <div
          class="backdrop"
          aria-hidden="true"
        >
          <img
            v-if="work.cover"
            :src="smallestUrl(work.cover)"
            alt=""
          >
        </div>
        <WorkCover
          class="cover"
          :cover="work.cover"
          :title="work.title"
          sizes="(max-width: 47.99rem) 7.5rem, 15rem"
          eager
        />
        <div class="info">
          <ul
            class="badges"
            aria-label="Detalhes"
          >
            <li>
              <UiBadge tone="accent">
                {{ WORK_TYPE_LABEL[work.type] ?? work.type }}
              </UiBadge>
            </li>
            <li>
              <UiBadge :tone="STATUS_TONE[work.status] ?? 'neutral'">
                {{ WORK_STATUS_LABEL[work.status] ?? work.status }}
              </UiBadge>
            </li>
            <li v-if="work.releaseYear">
              <UiBadge>{{ work.releaseYear }}</UiBadge>
            </li>
            <li>
              <UiBadge>{{ RATING_LABEL[work.contentRating] ?? work.contentRating }}</UiBadge>
            </li>
            <li>
              <UiBadge>Leitura: {{ DIRECTION_LABEL[work.readingDirection] }}</UiBadge>
            </li>
          </ul>

          <h1 class="title">
            {{ work.title }}
          </h1>
          <p
            v-if="work.altTitles.length === 1"
            class="alt"
          >
            {{ work.altTitles[0] }}
          </p>
          <details
            v-else-if="work.altTitles.length > 1"
            class="alt"
          >
            <summary>{{ work.altTitles[0] }} <span class="subtle">e mais {{ work.altTitles.length - 1 }}</span></summary>
            <ul>
              <li
                v-for="t in work.altTitles.slice(1)"
                :key="t"
              >
                {{ t }}
              </li>
            </ul>
          </details>

          <dl
            v-if="credits.length"
            class="credits"
          >
            <div
              v-for="g in credits"
              :key="g.label"
            >
              <dt>{{ g.label }}</dt>
              <dd>
                <NuxtLink
                  v-for="p in g.people"
                  :key="p.id"
                  :to="{ path: '/catalogo', query: { autor: p.id } }"
                  class="person"
                >
                  {{ p.name }}
                </NuxtLink>
              </dd>
            </div>
          </dl>

          <p class="stats">
            <span
              v-if="work.ratingAverage !== null"
              class="rating"
            >
              <Star
                :size="14"
                fill="currentColor"
                aria-hidden="true"
              />
              <span class="sr-only">Nota </span><strong>{{ formatRating(work.ratingAverage) }}</strong> ({{ work.ratingCount }} notas) ·
            </span>
            {{ work.chapterCount }} {{ work.chapterCount === 1 ? 'capítulo' : 'capítulos' }}<template v-if="work.favoriteCount > 0">
              · {{ work.favoriteCount }} {{ work.favoriteCount === 1 ? 'favorito' : 'favoritos' }}
            </template>
          </p>
          <p
            v-if="work.nextRelease"
            class="next"
          >
            <CalendarDays
              :size="16"
              aria-hidden="true"
            />
            <!-- the server writes these in its own time zone and the browser corrects them -->
            <span>
              Próximo capítulo ({{ work.nextRelease.displayNumber }}) <strong data-allow-mismatch="text">{{ releaseIn(work.nextRelease.scheduledAt) }}</strong>:
              <span data-allow-mismatch="text">{{ releaseDate(work.nextRelease.scheduledAt) }}</span><template v-if="work.nextRelease.paid"> para assinantes</template><template v-if="work.nextRelease.freeAt">; para todos, <span data-allow-mismatch="text">{{ releaseDate(work.nextRelease.freeAt) }}</span></template>.
              <NuxtLink to="/calendario">Calendário</NuxtLink>
            </span>
          </p>
        </div>
        <div class="cta">
          <div class="actions">
            <UiButton
              v-if="startTarget"
              :to="`/ler/${startTarget}`"
              variant="primary"
              size="lg"
            >
              {{ resume ? `Continuar · Cap. ${resume.displayNumber}` : 'Começar a ler' }}
            </UiButton>
            <template v-if="signedIn && work.viewer">
              <UiMenu
                :items="libraryItems"
                align="start"
              >
                <template #trigger>
                  <button
                    class="btn btn-lg"
                    type="button"
                  >
                    <component
                      :is="work.viewer.inLibrary ? BookmarkCheck : BookmarkPlus"
                      :size="20"
                      aria-hidden="true"
                    />
                    <span v-if="work.viewer.libraryStatus">
                      <span class="sr-only">Biblioteca: </span>{{ LIBRARY_STATUS_LABEL[work.viewer.libraryStatus] }}
                    </span>
                    <span v-else>Adicionar à biblioteca</span>
                  </button>
                </template>
              </UiMenu>
              <RatingControl
                :work="work"
                @rated="onRated"
              />
              <UiTooltip :content="work.viewer.isFavorite ? 'Remover dos favoritos' : 'Favoritar'">
                <button
                  class="btn btn-lg btn-icon fav"
                  type="button"
                  aria-label="Favorita"
                  :aria-pressed="work.viewer.isFavorite"
                  @click="toggleFavorite"
                >
                  <Heart
                    :size="20"
                    :fill="work.viewer.isFavorite ? 'currentColor' : 'none'"
                    aria-hidden="true"
                  />
                </button>
              </UiTooltip>
              <UiTooltip content="Adicionar a uma lista">
                <button
                  class="btn btn-lg btn-icon"
                  type="button"
                  aria-label="Adicionar a uma lista"
                  @click="addingToList = true"
                >
                  <ListPlus
                    :size="20"
                    aria-hidden="true"
                  />
                </button>
              </UiTooltip>
              <UiTooltip
                v-if="mutable"
                :content="work.viewer.notificationsMuted ? 'Voltar a avisar sobre capítulos novos' : 'Silenciar avisos de capítulos novos'"
              >
                <button
                  class="btn btn-lg btn-icon"
                  type="button"
                  aria-label="Silenciar avisos"
                  :aria-pressed="work.viewer.notificationsMuted"
                  @click="toggleMuted"
                >
                  <component
                    :is="work.viewer.notificationsMuted ? BellOff : Bell"
                    :size="20"
                    aria-hidden="true"
                  />
                </button>
              </UiTooltip>
            </template>
            <UiButton
              v-else-if="!signedIn"
              :to="{ path: '/entrar', query: { next: route.fullPath } }"
              size="lg"
              :icon="BookmarkPlus"
            >
              Entre para salvar
            </UiButton>
            <UiTooltip content="Compartilhar">
              <button
                class="btn btn-lg btn-icon btn-ghost"
                type="button"
                aria-label="Compartilhar"
                @click="share(work.title)"
              >
                <Share2
                  :size="20"
                  aria-hidden="true"
                />
              </button>
            </UiTooltip>
          </div>
          <p
            v-if="actionError"
            class="field-error"
            role="alert"
          >
            {{ errorMessage(actionError) }}
          </p>
          <AddToListDialog
            v-if="signedIn && work.viewer"
            v-model:open="addingToList"
            :work-id="work.id"
            :title="work.title"
          />
        </div>
      </header>

      <div class="body">
        <div class="main-col">
          <section
            class="section"
            aria-labelledby="h-sinopse"
          >
            <h2
              id="h-sinopse"
              class="sr-only"
            >
              Sinopse
            </h2>
            <p
              id="sinopse"
              ref="synopsisEl"
              class="synopsis"
              :class="{ clamped: !synopsisOpen }"
            >
              {{ work.synopsis || 'Sem sinopse.' }}
            </p>
            <button
              v-if="synopsisClamped || synopsisOpen"
              class="btn btn-link btn-sm"
              type="button"
              aria-controls="sinopse"
              :aria-expanded="synopsisOpen"
              @click="synopsisOpen = !synopsisOpen"
            >
              {{ synopsisOpen ? 'Ler menos' : 'Ler mais' }}
            </button>
            <ul
              v-if="work.genres.length || work.tags.length"
              class="terms"
              aria-label="Gêneros e tags"
            >
              <li
                v-for="g in work.genres"
                :key="g.id"
              >
                <UiChip :to="{ path: '/catalogo', query: { genero: g.id } }">
                  {{ g.name }}
                </UiChip>
              </li>
              <li
                v-for="t in work.tags"
                :key="t.id"
              >
                <UiChip :to="{ path: '/catalogo', query: { tag: t.id } }">
                  #{{ t.name }}
                </UiChip>
              </li>
            </ul>
            <p
              v-if="work.sources.length"
              class="sources"
            >
              Dados da obra:
              <template
                v-for="(s, i) in work.sources"
                :key="s.source"
              >
                {{ i ? ' e ' : '' }}<a
                  :href="s.url"
                  target="_blank"
                  rel="noopener noreferrer"
                >{{ SOURCE_NAME[s.source] ?? 'fonte pública' }}<span class="sr-only"> (abre em outra aba)</span></a>
              </template>
            </p>
            <p class="sources">
              <NuxtLink :to="{ path: '/direitos-autorais', query: { obra: work.slug } }">
                Denunciar uso sem autorização
              </NuxtLink>
            </p>
          </section>

          <ChapterList
            :work-id="work.id"
            :volumes="work.volumes"
            :current-id="resume?.id ?? null"
          />
        </div>
      </div>

      <AdSlot
        class="similar"
        :ads="detail.data.value?.promo ?? null"
        position="WORK"
      />
      <AppearsIn
        :work-id="work.id"
        class="similar"
      />
      <WorkRail
        v-if="similarWorks.length"
        class="similar"
        title="Obras parecidas"
        heading-id="h-parecidas"
        :items="similarWorks"
        :more-to="similar.data.value ? `/catalogo?genero=${similar.data.value.genre.id}` : undefined"
      >
        <template #item="{ item }">
          <WorkCard :work="item" />
        </template>
      </WorkRail>
    </article>
  </StateBlock>
</template>

<style scoped>
.sources {
  margin: var(--space-3) 0 0;
  color: var(--muted);
  font-size: var(--text-sm);
}

.banner {
  position: relative;
  isolation: isolate;
  overflow: hidden;
  display: grid;
  grid-template-columns: minmax(10rem, 15rem) 1fr;
  grid-template-rows: auto auto;
  gap: var(--space-5) var(--space-8);
  align-content: end;
  padding: var(--space-8);
  border-radius: var(--radius-xl);
  background: var(--surface);
  border: var(--border-width) solid var(--border);
}

.backdrop {
  position: absolute;
  inset: 0;
  z-index: -1;
}

.backdrop img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  filter: blur(40px) saturate(1.3);
  transform: scale(1.2);
  opacity: 0.5;
}

/* readable text over any cover, in every theme */
.backdrop::after {
  content: '';
  position: absolute;
  inset: 0;
  background: linear-gradient(180deg, color-mix(in srgb, var(--surface) 40%, transparent), var(--surface) 75%);
}

.cover {
  grid-row: 1 / 3;
  align-self: end;
  box-shadow: var(--shadow-lg);
}

.cta {
  grid-column: 2;
}

.info {
  min-width: 0;
}

.badges {
  list-style: none;
  margin: 0 0 var(--space-3);
  padding: 0;
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}

.title {
  margin: 0;
  font-size: var(--text-4xl);
  line-height: var(--leading-tight);
}

.alt {
  margin: var(--space-1) 0 0;
  color: var(--muted);
}

.alt summary {
  cursor: pointer;
}

.alt ul {
  margin: var(--space-1) 0 0;
  padding-left: var(--space-5);
}

.credits {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2) var(--space-6);
  margin: var(--space-4) 0 0;
}

.credits dt {
  font-size: var(--text-xs);
  color: var(--muted);
  text-transform: uppercase;
  letter-spacing: var(--tracking-wide);
}

.credits dd {
  margin: var(--space-0-5) 0 0;
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1) var(--space-3);
}

.person {
  font-weight: var(--weight-semibold);
}

.next {
  display: flex;
  gap: var(--space-2);
  margin: 0;
  font-size: var(--text-sm);
}

.next svg {
  flex: none;
  margin-top: 0.2em;
}

.stats {
  margin: var(--space-3) 0 0;
  color: var(--muted);
  font-size: var(--text-sm);
}

.rating {
  white-space: nowrap;
}

.rating svg {
  margin-right: var(--space-0-5);
  vertical-align: -0.125em;
  color: var(--accent-text);
}

.rating strong {
  color: var(--fg);
}

.actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-3);
}

.fav[aria-pressed='true'] {
  color: var(--accent-text);
  border-color: var(--accent);
}

.body {
  margin-top: var(--space-8);
}

.main-col {
  display: grid;
  gap: var(--space-10);
  max-width: 52rem;
}

.synopsis {
  margin: 0;
  max-width: 70ch;
  font-size: var(--text-lg);
  line-height: var(--leading-normal);
  white-space: pre-line;
}

.synopsis.clamped {
  overflow: hidden;
  display: -webkit-box;
  -webkit-line-clamp: 4;
  line-clamp: 4;
  -webkit-box-orient: vertical;
}

.terms {
  list-style: none;
  margin: var(--space-4) 0 0;
  padding: 0;
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}

.similar {
  margin-top: var(--space-12);
}

@media (width < 768px) {
  .banner {
    grid-template-columns: 7.5rem 1fr;
    gap: var(--space-4);
    align-items: start;
    margin-inline: calc(-1 * var(--container-gutter));
    margin-top: calc(-1 * var(--space-6));
    padding: var(--space-5) var(--container-gutter);
    border-radius: 0;
    border-inline: 0;
    border-top: 0;
  }

  .title {
    font-size: var(--text-2xl);
  }

  .cover {
    grid-row: 1;
    align-self: start;
  }

  .cta {
    grid-column: 1 / -1;
  }

  .synopsis {
    font-size: var(--text-base);
  }
}

/* phones: title and numbers beside the cover; the rest uses the whole width */
@media (width < 480px) {
  .banner {
    grid-template-columns: 6.5rem minmax(0, 1fr);
    grid-template-rows: auto auto 1fr;
    gap: 0 var(--space-4);
  }

  .info {
    display: contents;
  }

  .cover {
    grid-row: 1 / 4;
  }

  .title,
  .alt,
  .stats {
    grid-column: 2;
  }

  .title {
    grid-row: 1;
  }

  .alt {
    grid-row: 2;
  }

  .stats {
    grid-row: 3;
    margin-top: var(--space-2);
  }

  .badges,
  .credits,
  .next {
    grid-column: 1 / -1;
    margin: var(--space-4) 0 0;
  }

  .cta {
    margin-top: var(--space-5);
  }

  .actions {
    gap: var(--space-2);
  }

  .actions > .btn:not(.btn-icon) {
    flex: 1 1 auto;
    padding-inline: var(--space-4);
  }

  .actions > .btn:first-child {
    flex-basis: 100%;
  }
}
</style>
