<script setup lang="ts">
import { CLEAR_HISTORY, MY_FAVORITES, MY_HISTORY, MY_LIBRARY } from '~/graphql/operations'
import type { ChapterRef, Connection, Image, LibraryStatus, WorkCard } from '~/graphql/types'

definePageMeta({ middleware: 'auth' })
useHead({ title: 'Biblioteca — Mangytoons' })
const api = useApi()
const route = useRoute()
const router = useRouter()

type Tab = 'biblioteca' | 'favoritos' | 'historico'
const TABS: { key: Tab, label: string }[] = [
  { key: 'biblioteca', label: 'Biblioteca' },
  { key: 'favoritos', label: 'Favoritos' },
  { key: 'historico', label: 'Histórico' },
]
const tab = computed<Tab>(() => (TABS.some(t => t.key === route.query.aba) ? route.query.aba as Tab : 'biblioteca'))
const status = computed(() => (typeof route.query.status === 'string' && route.query.status in LIBRARY_STATUS_LABEL ? route.query.status as LibraryStatus : null))

interface LibraryItem { status: LibraryStatus, updatedAt: string, work: (WorkCard & { viewer: { progress: { pageNumber: number, chapter: ChapterRef | null } | null } | null }) | null }
interface FavoriteItem { createdAt: string, work: WorkCard | null }
interface HistoryItem { pageNumber: number, completed: boolean, lastReadAt: string, chapter: (ChapterRef & { pageCount: number }) | null, work: { id: string, slug: string, title: string, cover: Image | null } | null }

const items = ref<(LibraryItem | FavoriteItem | HistoryItem)[]>([])
const total = ref(0)
const cursor = ref<string | null>(null)
const hasMore = ref(false)

async function fetchPage(after: string | null) {
  if (tab.value === 'biblioteca') {
    const d = await api.request<{ myLibrary: Connection<LibraryItem> }>(MY_LIBRARY, { status: status.value, after })
    return d.myLibrary
  }
  if (tab.value === 'favoritos') {
    const d = await api.request<{ myFavorites: Connection<FavoriteItem> }>(MY_FAVORITES, { after })
    return d.myFavorites
  }
  const d = await api.request<{ myReadingHistory: Connection<HistoryItem> }>(MY_HISTORY, { after })
  return d.myReadingHistory
}

const list = useAsync(async () => {
  const c = await fetchPage(null)
  items.value = c.nodes
  total.value = c.totalCount
  cursor.value = c.pageInfo.endCursor
  hasMore.value = c.pageInfo.hasNextPage
  return true
}, { watch: [tab, status] })

const loadingMore = ref(false)
async function loadMore() {
  loadingMore.value = true
  try {
    const c = await fetchPage(cursor.value)
    items.value.push(...c.nodes)
    cursor.value = c.pageInfo.endCursor
    hasMore.value = c.pageInfo.hasNextPage
  }
  finally {
    loadingMore.value = false
  }
}

const clearing = ref(false)
async function clearHistory() {
  if (!confirm('Apagar todo o histórico de leitura? O progresso salvo das obras continua.')) return
  clearing.value = true
  try {
    await api.request(CLEAR_HISTORY)
    await list.refresh()
  }
  finally {
    clearing.value = false
  }
}

const libraryItems = computed(() => items.value as LibraryItem[])
const favoriteItems = computed(() => items.value as FavoriteItem[])
const historyItems = computed(() => items.value as HistoryItem[])
</script>

<template>
  <div>
    <h1>Minha biblioteca</h1>
    <div
      role="tablist"
      aria-label="Seções"
      class="tabs"
    >
      <NuxtLink
        v-for="t in TABS"
        :key="t.key"
        role="tab"
        :aria-selected="tab === t.key"
        class="tab"
        :to="{ query: { aba: t.key } }"
        replace
      >
        {{ t.label }}
      </NuxtLink>
    </div>

    <div
      v-if="tab === 'biblioteca'"
      class="row filters"
    >
      <button
        class="chip"
        :aria-pressed="!status"
        @click="router.replace({ query: { aba: 'biblioteca' } })"
      >
        Todas
      </button>
      <button
        v-for="(label, key) in LIBRARY_STATUS_LABEL"
        :key="key"
        class="chip"
        :aria-pressed="status === key"
        @click="router.replace({ query: { aba: 'biblioteca', status: key } })"
      >
        {{ label }}
      </button>
    </div>
    <div
      v-if="tab === 'historico' && total"
      class="row filters"
    >
      <button
        class="btn btn-sm"
        :disabled="clearing"
        @click="clearHistory"
      >
        Limpar histórico
      </button>
    </div>

    <StateBlock
      :pending="list.pending.value"
      :error="list.error.value"
      :empty="!items.length"
      :empty-text="tab === 'favoritos' ? 'Você ainda não favoritou nenhuma obra.' : tab === 'historico' ? 'Nenhuma leitura registrada.' : 'Sua biblioteca está vazia.'"
      @retry="list.refresh"
    >
      <ul
        v-if="tab === 'biblioteca'"
        class="grid"
      >
        <template
          v-for="i in libraryItems"
          :key="i.work?.id"
        >
          <li v-if="i.work">
            <WorkCard
              :work="i.work"
              :to="i.work.viewer?.progress?.chapter ? `/ler/${i.work.viewer.progress.chapter.id}` : undefined"
              :subtitle="`${LIBRARY_STATUS_LABEL[i.status]}${i.work.viewer?.progress?.chapter ? ` · Cap. ${i.work.viewer.progress.chapter.displayNumber}` : ''}`"
            />
          </li>
        </template>
      </ul>
      <ul
        v-else-if="tab === 'favoritos'"
        class="grid"
      >
        <template
          v-for="i in favoriteItems"
          :key="i.work?.id"
        >
          <li v-if="i.work">
            <WorkCard :work="i.work" />
          </li>
        </template>
      </ul>
      <ol
        v-else
        class="history"
      >
        <template
          v-for="i in historyItems"
          :key="`${i.chapter?.id}`"
        >
          <li v-if="i.work && i.chapter">
            <NuxtLink :to="`/ler/${i.chapter.id}`">
              <strong>{{ i.work.title }}</strong>
              <span>{{ chapterLabel(i.chapter) }}</span>
              <span class="muted">
                {{ i.completed ? 'Lido' : `Pág. ${i.pageNumber}/${i.chapter.pageCount}` }} · {{ relativeTime(i.lastReadAt) }}
              </span>
            </NuxtLink>
          </li>
        </template>
      </ol>
      <div class="more">
        <button
          v-if="hasMore"
          class="btn"
          :disabled="loadingMore"
          @click="loadMore"
        >
          Carregar mais
        </button>
      </div>
    </StateBlock>
  </div>
</template>

<style scoped>
.tabs {
  display: flex;
  gap: 0.25rem;
  border-bottom: 1px solid var(--border);
  margin-bottom: 1rem;
}

.tab {
  padding: 0.6rem 1rem;
  text-decoration: none;
  font-weight: 600;
  border-bottom: 3px solid transparent;
}

.tab[aria-selected='true'] {
  border-color: var(--accent);
  color: var(--accent);
}

.filters {
  margin-bottom: 1rem;
}

.grid {
  list-style: none;
  padding: 0;
  margin: 0;
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
  gap: 1.25rem 1rem;
}

.history {
  list-style: none;
  padding: 0;
  margin: 0;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  overflow: hidden;
}

.history li + li {
  border-top: 1px solid var(--border);
}

.history a {
  display: grid;
  gap: 0.1rem;
  padding: 0.75rem 1rem;
  text-decoration: none;
  background: var(--surface);
}

.history a:hover {
  background: var(--surface-2);
}

.more {
  display: grid;
  justify-items: center;
  margin-top: 1.5rem;
}
</style>
