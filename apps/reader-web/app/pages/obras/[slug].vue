<script setup lang="ts">
import { ADD_FAVORITE, FIRST_CHAPTER, REMOVE_FAVORITE, REMOVE_LIBRARY, SET_LIBRARY, WORK_CHAPTERS, WORK_DETAIL } from '~/graphql/operations'
import { resumeTarget, type ChapterListItem, type ChapterRef, type Connection, type LibraryStatus, type WorkDetail } from '~/graphql/types'

const api = useApi()
const route = useRoute()
const { signedIn } = useSession()
const slug = computed(() => String(route.params.slug))

const detail = useAsync(() => api.request<{ work: WorkDetail | null }>(WORK_DETAIL, { slug: slug.value }), { watch: [slug, signedIn] })
const work = computed(() => detail.data.value?.work ?? null)
useHead(() => ({ title: work.value ? `${work.value.title} — Mangytoons` : 'Obra — Mangytoons' }))

// chapters
const descending = ref(false)
const chapters = ref<ChapterListItem[]>([])
const chapterTotal = ref(0)
const chapterCursor = ref<string | null>(null)
const chapterMore = ref(false)
const chapterList = useAsync(async () => {
  if (!work.value) return null
  const d = await api.request<{ work: { chapters: Connection<ChapterListItem> } }>(WORK_CHAPTERS, { id: work.value.id, descending: descending.value })
  chapters.value = d.work.chapters.nodes
  chapterTotal.value = d.work.chapters.totalCount
  chapterCursor.value = d.work.chapters.pageInfo.endCursor
  chapterMore.value = d.work.chapters.pageInfo.hasNextPage
  return true
}, { watch: [() => work.value?.id, descending], immediate: false })
const loadingMore = ref(false)
async function moreChapters() {
  if (!work.value) return
  loadingMore.value = true
  try {
    const d = await api.request<{ work: { chapters: Connection<ChapterListItem> } }>(WORK_CHAPTERS, { id: work.value.id, descending: descending.value, after: chapterCursor.value })
    chapters.value.push(...d.work.chapters.nodes)
    chapterCursor.value = d.work.chapters.pageInfo.endCursor
    chapterMore.value = d.work.chapters.pageInfo.hasNextPage
  }
  finally {
    loadingMore.value = false
  }
}

// reading entry point: resume, or first chapter
const startTarget = ref<string | null>(null)
const resume = ref<ChapterRef | null>(null)
watch(work, async (w) => {
  startTarget.value = null
  resume.value = null
  if (!w) return
  const target = resumeTarget(w.viewer?.progress)
  if (target) {
    startTarget.value = target.chapter.id
    resume.value = target.chapter
    return
  }
  const d = await api.request<{ work: { chapters: { nodes: { id: string }[] } } }>(FIRST_CHAPTER, { id: w.id }).catch(() => null)
  startTarget.value = d?.work.chapters.nodes[0]?.id ?? null
}, { immediate: true })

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
</script>

<template>
  <StateBlock
    :pending="detail.pending.value && !work"
    :error="detail.error.value"
    :empty="!detail.pending.value && !work"
    @retry="detail.refresh"
  >
    <template #empty>
      <h1>Obra não encontrada</h1>
      <p>Ela pode ter sido removida ou ainda não foi publicada.</p>
      <NuxtLink
        class="btn"
        to="/catalogo"
      >Ir para o catálogo</NuxtLink>
    </template>
    <article
      v-if="work"
      class="work"
    >
      <div class="hero">
        <WorkCover
          class="cover"
          :cover="work.cover"
          :title="work.title"
          eager
        />
        <div class="info">
          <p class="muted kicker">
            {{ WORK_TYPE_LABEL[work.type] }} · {{ WORK_STATUS_LABEL[work.status] }}
            <span v-if="work.releaseYear"> · {{ work.releaseYear }}</span>
          </p>
          <h1>{{ work.title }}</h1>
          <p
            v-if="work.altTitles.length"
            class="muted"
          >
            {{ work.altTitles.join(' · ') }}
          </p>
          <dl class="facts">
            <template v-if="work.authors.length">
              <dt>Autoria</dt>
              <dd>{{ work.authors.map(a => a.name).join(', ') }}</dd>
            </template>
            <template v-if="work.artists.length">
              <dt>Arte</dt>
              <dd>{{ work.artists.map(a => a.name).join(', ') }}</dd>
            </template>
            <dt>Leitura</dt>
            <dd>{{ DIRECTION_LABEL[work.readingDirection] }}</dd>
            <dt>Classificação</dt>
            <dd>{{ RATING_LABEL[work.contentRating] }}</dd>
            <dt>Capítulos</dt>
            <dd>{{ work.chapterCount }}</dd>
            <dt>Favoritos</dt>
            <dd>{{ work.favoriteCount }}</dd>
          </dl>
          <div
            v-if="work.genres.length || work.tags.length"
            class="row"
          >
            <NuxtLink
              v-for="g in work.genres"
              :key="g.id"
              class="chip"
              :to="{ path: '/catalogo', query: { genero: g.id } }"
            >
              {{ g.name }}
            </NuxtLink>
            <span
              v-for="t in work.tags"
              :key="t.id"
              class="chip muted"
            >#{{ t.name }}</span>
          </div>

          <div class="actions row">
            <NuxtLink
              v-if="startTarget"
              class="btn btn-primary"
              :to="`/ler/${startTarget}`"
            >
              <template v-if="resume">
                Continuar · Cap. {{ resume.displayNumber }}
              </template>
              <template v-else>
                Começar a ler
              </template>
            </NuxtLink>
            <template v-if="signedIn && work.viewer">
              <label
                class="sr-only"
                for="estante"
              >Status na biblioteca</label>
              <select
                id="estante"
                class="input shelf"
                :value="work.viewer.libraryStatus ?? ''"
                @change="setLibrary(($event.target as HTMLSelectElement).value as LibraryStatus | '')"
              >
                <option value="">
                  Fora da biblioteca
                </option>
                <option
                  v-for="(label, key) in LIBRARY_STATUS_LABEL"
                  :key="key"
                  :value="key"
                >
                  {{ label }}
                </option>
              </select>
              <button
                class="btn"
                :aria-pressed="work.viewer.isFavorite"
                @click="toggleFavorite"
              >
                <span aria-hidden="true">{{ work.viewer.isFavorite ? '★' : '☆' }}</span>
                {{ work.viewer.isFavorite ? 'Favorita' : 'Favoritar' }}
              </button>
            </template>
            <NuxtLink
              v-else-if="!signedIn"
              class="btn"
              :to="{ path: '/entrar', query: { next: route.fullPath } }"
            >
              Entre para salvar na biblioteca
            </NuxtLink>
          </div>
          <p
            v-if="actionError"
            class="field-error"
            role="alert"
          >
            {{ errorMessage(actionError) }}
          </p>
        </div>
      </div>

      <section
        class="section"
        aria-labelledby="h-sinopse"
      >
        <h2 id="h-sinopse">
          Sinopse
        </h2>
        <p class="synopsis">
          {{ work.synopsis || 'Sem sinopse.' }}
        </p>
      </section>

      <section
        class="section"
        aria-labelledby="h-capitulos"
      >
        <div class="section-head">
          <h2 id="h-capitulos">
            Capítulos <span class="muted">({{ chapterTotal }})</span>
          </h2>
          <button
            class="btn btn-sm"
            @click="descending = !descending"
          >
            {{ descending ? 'Mais recentes primeiro' : 'Mais antigos primeiro' }}
          </button>
        </div>
        <StateBlock
          :pending="chapterList.pending.value && !chapters.length"
          :error="chapterList.error.value"
          :empty="!chapters.length"
          empty-text="Nenhum capítulo publicado ainda."
          @retry="chapterList.refresh"
        >
          <ol class="chapters">
            <li
              v-for="c in chapters"
              :key="c.id"
            >
              <NuxtLink
                :to="`/ler/${c.id}`"
                :class="{ read: c.readState?.completed }"
              >
                <span class="ch-title">{{ chapterLabel(c) }}</span>
                <span class="muted small">
                  <template v-if="c.readState?.completed">Lido · </template>
                  <template v-else-if="c.readState">Pág. {{ c.readState.pageNumber }}/{{ c.pageCount }} · </template>
                  {{ relativeTime(c.publishedAt) }}
                </span>
              </NuxtLink>
            </li>
          </ol>
          <button
            v-if="chapterMore"
            class="btn"
            :disabled="loadingMore"
            @click="moreChapters"
          >
            Mais capítulos
          </button>
        </StateBlock>
      </section>
    </article>
  </StateBlock>
</template>

<style scoped>
.hero {
  display: grid;
  grid-template-columns: minmax(140px, 240px) 1fr;
  gap: 1.5rem;
  margin-top: 1.5rem;
}

@media (max-width: 640px) {
  .hero {
    grid-template-columns: 1fr;
  }

  .cover {
    max-width: 200px;
  }
}

h1 {
  margin: 0.2rem 0;
}

.kicker {
  margin: 0;
  text-transform: uppercase;
  font-size: 0.8rem;
  letter-spacing: 0.04em;
}

.facts {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: 0.2rem 1rem;
  margin: 1rem 0;
}

.facts dt {
  font-weight: 600;
}

.facts dd {
  margin: 0;
}

.actions {
  margin-top: 1.25rem;
}

.shelf {
  width: auto;
}

.synopsis {
  white-space: pre-line;
  max-width: 70ch;
}

.chapters {
  list-style: none;
  padding: 0;
  margin: 0 0 1rem;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  overflow: hidden;
}

.chapters li + li {
  border-top: 1px solid var(--border);
}

.chapters a {
  display: flex;
  justify-content: space-between;
  gap: 1rem;
  padding: 0.75rem 1rem;
  text-decoration: none;
  background: var(--surface);
}

.chapters a:hover {
  background: var(--surface-2);
}

.chapters a.read .ch-title {
  color: var(--muted);
}

.small {
  font-size: 0.85rem;
  white-space: nowrap;
}
</style>
