<script setup lang="ts">
import { BookMarked, Heart, History, ListPlus, Trash2 } from 'lucide-vue-next'
import { CLEAR_HISTORY, LIBRARY_COUNTS, MY_FAVORITES, MY_HISTORY, MY_LIBRARY } from '~/graphql/operations'
import type { ChapterRef, Connection, Image, LibraryStatus, ReadingStats, WorkCard } from '~/graphql/types'
import { groupByDay, LIBRARY_FILTERS, LIBRARY_SORTS } from '~/utils/library'

definePageMeta({ middleware: 'auth' })
useHead({ title: 'Biblioteca — Mangytoons' })
const api = useApi()
const route = useRoute()
const router = useRouter()
const toast = useUiToast()

type Tab = 'biblioteca' | 'favoritos' | 'listas' | 'historico'
const tab = computed<Tab>(() => (['favoritos', 'listas', 'historico'].includes(route.query.aba as string) ? route.query.aba as Tab : 'biblioteca'))
const status = computed(() => (typeof route.query.status === 'string' && route.query.status in LIBRARY_STATUS_LABEL ? route.query.status as LibraryStatus : null))
const sort = computed(() => (LIBRARY_SORTS.some(s => s.value === route.query.ordem) ? route.query.ordem as string : 'UPDATED_DESC'))

interface Progress { pageNumber: number, completed: boolean, chapter: (ChapterRef & { pageCount: number }) | null }
interface LibraryItem { status: LibraryStatus, updatedAt: string, work: (WorkCard & { viewer: { progress: Progress | null } | null }) | null }
interface FavoriteItem { createdAt: string, work: WorkCard | null }
interface HistoryItem { pageNumber: number, completed: boolean, lastReadAt: string, chapter: (ChapterRef & { pageCount: number }) | null, work: { id: string, slug: string, title: string, cover: Image | null } | null }

// ----- counts (section tabs and status chips) ---------------------------------------
const counts = useAsync(() => api.request<{ myReadingStats: Pick<ReadingStats, 'favorites' | 'library'>, myReadingHistory: { totalCount: number }, myLists: { id: string }[] }>(LIBRARY_COUNTS))
const SECTIONS = computed(() => {
  const c = counts.data.value
  return [
    { key: 'biblioteca' as const, label: 'Biblioteca', icon: BookMarked, count: c?.myReadingStats.library.total },
    { key: 'favoritos' as const, label: 'Favoritos', icon: Heart, count: c?.myReadingStats.favorites },
    { key: 'listas' as const, label: 'Listas', icon: ListPlus, count: c?.myLists.length },
    { key: 'historico' as const, label: 'Histórico', icon: History, count: c?.myReadingHistory.totalCount },
  ]
})

const strip = useTemplateRef<HTMLElement>('strip')
watch([tab, SECTIONS], () => nextTick(() => revealInStrip(strip.value, strip.value?.querySelector<HTMLElement>('[aria-current=page]'))), { immediate: true })

// ----- the list ---------------------------------------------------------------------
const items = ref<(LibraryItem | FavoriteItem | HistoryItem)[]>([])
const total = ref(0)
const cursor = ref<string | null>(null)
const hasMore = ref(false)

async function fetchPage(after: string | null) {
  if (tab.value === 'biblioteca') {
    const d = await api.request<{ myLibrary: Connection<LibraryItem> }>(MY_LIBRARY, { status: status.value, sort: sort.value, after })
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
  items.value = []
  hasMore.value = false
  if (tab.value === 'listas') return true
  const c = await fetchPage(null)
  items.value = c.nodes
  total.value = c.totalCount
  cursor.value = c.pageInfo.endCursor
  hasMore.value = c.pageInfo.hasNextPage
  return true
}, { watch: [tab, status, sort] })

const loadingMore = ref(false)
async function loadMore() {
  loadingMore.value = true
  try {
    const c = await fetchPage(cursor.value)
    items.value.push(...c.nodes)
    cursor.value = c.pageInfo.endCursor
    hasMore.value = c.pageInfo.hasNextPage
  }
  catch (e) {
    toast.push({ title: 'Não foi possível carregar mais', description: errorMessage(e), tone: 'danger' })
  }
  finally {
    loadingMore.value = false
  }
}

function setQuery(q: Record<string, string | undefined>) {
  router.replace({ query: { ...route.query, ...q } })
}
const sortModel = computed({
  get: () => sort.value,
  set: (v: string | null) => setQuery({ ordem: v && v !== 'UPDATED_DESC' ? v : undefined }),
})

// ----- history ---------------------------------------------------------------------
const confirmClear = ref(false)
const clearing = ref(false)
async function clearHistory() {
  clearing.value = true
  try {
    await api.request(CLEAR_HISTORY)
    confirmClear.value = false
    toast.push({ title: 'Histórico apagado', tone: 'ok' })
    await Promise.all([list.refresh(), counts.refresh()])
  }
  catch (e) {
    toast.push({ title: 'Não foi possível apagar o histórico', description: errorMessage(e), tone: 'danger' })
  }
  finally {
    clearing.value = false
  }
}

const libraryItems = computed(() => (items.value as LibraryItem[]).filter(i => i.work))
const favoriteItems = computed(() => (items.value as FavoriteItem[]).filter(i => i.work))
const historyGroups = computed(() => groupByDay((items.value as HistoryItem[]).filter(i => i.work && i.chapter), i => i.lastReadAt))

/** "Lendo · Cap. 2 de 5": where the reader stopped and how far the work goes */
function librarySubtitle(i: LibraryItem): string {
  const stopped = i.work?.viewer?.progress?.chapter?.displayNumber
  const latest = i.work?.latestChapter?.displayNumber
  const where = stopped ? (latest && latest !== stopped ? `Cap. ${stopped} de ${latest}` : `Cap. ${stopped}`) : latest ? `${latest} cap.` : ''
  return [LIBRARY_STATUS_LABEL[i.status], where].filter(Boolean).join(' · ')
}
function libraryProgress(i: LibraryItem) {
  const p = i.work?.viewer?.progress
  return p ? progressRatio(p.pageNumber, p.chapter?.pageCount, p.completed) : null
}

const EMPTY = computed(() => {
  if (tab.value === 'favoritos') return { title: 'Nenhuma favorita ainda', description: 'Toque no coração na página de uma obra para guardá-la aqui.', icon: Heart }
  if (tab.value === 'historico') return { title: 'Nada lido por aqui', description: 'Os capítulos que você abrir aparecem aqui, do mais recente para o mais antigo.', icon: History }
  if (status.value) return { title: `Nenhuma obra em "${LIBRARY_STATUS_LABEL[status.value]}"`, description: 'Mude o status de uma obra pela página dela ou veja todas as obras da biblioteca.', icon: BookMarked }
  return { title: 'Sua biblioteca está vazia', description: 'Adicione obras pela página de cada uma para acompanhar o que está lendo e o que quer ler.', icon: BookMarked }
})
</script>

<template>
  <div class="library">
    <header class="page-head">
      <h1>Minha biblioteca</h1>
      <nav
        ref="strip"
        class="sections"
        aria-label="Seções da biblioteca"
      >
        <NuxtLink
          v-for="s in SECTIONS"
          :key="s.key"
          class="section-link"
          :to="{ query: { aba: s.key === 'biblioteca' ? undefined : s.key } }"
          :aria-current="tab === s.key ? 'page' : undefined"
          replace
        >
          <component
            :is="s.icon"
            :size="16"
            aria-hidden="true"
          />
          {{ s.label }}
          <span
            v-if="s.count !== undefined"
            class="badge"
          >{{ s.count }}</span>
        </NuxtLink>
      </nav>
    </header>

    <div
      v-if="tab === 'biblioteca'"
      class="toolbar"
    >
      <div
        class="chips"
        role="group"
        aria-label="Filtrar por status"
      >
        <UiChip
          :pressed="!status"
          :count="counts.data.value?.myReadingStats.library.total"
          @click="setQuery({ status: undefined })"
        >
          Todas
        </UiChip>
        <UiChip
          v-for="f in LIBRARY_FILTERS"
          :key="f.status"
          :pressed="status === f.status"
          :count="counts.data.value?.myReadingStats.library[f.stat]"
          @click="setQuery({ status: f.status })"
        >
          {{ LIBRARY_STATUS_LABEL[f.status] }}
        </UiChip>
      </div>
      <div class="sort">
        <label
          class="label"
          for="ordem"
        >Ordenar</label>
        <UiSelect
          id="ordem"
          v-model="sortModel"
          :options="[...LIBRARY_SORTS]"
          size="sm"
        />
      </div>
    </div>
    <div
      v-else-if="tab === 'historico' && total"
      class="toolbar"
    >
      <p class="muted">
        {{ total }} {{ total === 1 ? 'capítulo lido' : 'capítulos lidos' }}
      </p>
      <UiButton
        size="sm"
        variant="ghost"
        :icon="Trash2"
        @click="confirmClear = true"
      >
        Limpar histórico
      </UiButton>
    </div>

    <MyLists v-if="tab === 'listas'" />
    <WorkGrid
      v-else-if="list.pending.value && !items.length && tab !== 'historico'"
      :works="[]"
      :skeletons="12"
    />
    <div
      v-else-if="list.pending.value && !items.length"
      class="history-skeleton"
      aria-hidden="true"
    >
      <UiSkeleton
        v-for="n in 6"
        :key="n"
        height="4.5rem"
      />
    </div>
    <StateBlock
      v-else
      :pending="false"
      :error="list.error.value"
      @retry="list.refresh"
    >
      <UiEmptyState
        v-if="!items.length"
        :icon="EMPTY.icon"
        :title="EMPTY.title"
        :description="EMPTY.description"
      >
        <UiButton
          v-if="status"
          variant="secondary"
          @click="setQuery({ status: undefined })"
        >
          Ver todas
        </UiButton>
        <UiButton
          to="/catalogo"
          variant="primary"
        >
          Explorar o catálogo
        </UiButton>
      </UiEmptyState>

      <ul
        v-else-if="tab === 'biblioteca'"
        class="grid"
        aria-label="Obras da biblioteca"
      >
        <li
          v-for="i in libraryItems"
          :key="i.work!.id"
        >
          <WorkCard
            :work="i.work!"
            :to="i.work!.viewer?.progress?.chapter ? `/ler/${i.work!.viewer.progress.chapter.id}` : undefined"
            :subtitle="librarySubtitle(i)"
            :progress="libraryProgress(i)"
          />
        </li>
      </ul>

      <ul
        v-else-if="tab === 'favoritos'"
        class="grid"
        aria-label="Obras favoritas"
      >
        <li
          v-for="i in favoriteItems"
          :key="i.work!.id"
        >
          <WorkCard :work="i.work!" />
        </li>
      </ul>

      <div
        v-else
        class="history"
      >
        <section
          v-for="g in historyGroups"
          :key="g.label"
          :aria-labelledby="`dia-${g.label}`"
        >
          <h2
            :id="`dia-${g.label}`"
            class="day"
          >
            {{ g.label }}
          </h2>
          <ol>
            <li
              v-for="i in g.items"
              :key="i.chapter!.id"
            >
              <NuxtLink
                class="entry"
                :to="`/ler/${i.chapter!.id}`"
              >
                <WorkCover
                  class="thumb"
                  :cover="i.work!.cover"
                  :title="i.work!.title"
                  sizes="2.75rem"
                  decorative
                />
                <span class="text">
                  <strong>{{ i.work!.title }}</strong>
                  <span>{{ chapterLabel(i.chapter!) }}</span>
                  <span class="meta">
                    {{ i.completed ? 'Lido' : `Página ${i.pageNumber} de ${i.chapter!.pageCount}` }}
                    · <time
                      :datetime="i.lastReadAt"
                      :title="new Date(i.lastReadAt).toLocaleString('pt-BR')"
                    >{{ relativeTime(i.lastReadAt) }}</time>
                  </span>
                </span>
                <span
                  class="bar"
                  aria-hidden="true"
                >
                  <span :style="{ width: `${(progressRatio(i.pageNumber, i.chapter!.pageCount, i.completed) ?? 0) * 100}%` }" />
                </span>
              </NuxtLink>
            </li>
          </ol>
        </section>
      </div>

      <div
        v-if="hasMore"
        class="more"
      >
        <UiButton
          variant="secondary"
          :loading="loadingMore"
          @click="loadMore"
        >
          Carregar mais
        </UiButton>
      </div>
    </StateBlock>

    <UiDialog
      v-model:open="confirmClear"
      title="Apagar o histórico?"
      description="A lista de capítulos lidos será apagada. O progresso de cada obra, a biblioteca e as favoritas continuam."
      size="sm"
    >
      <template #footer>
        <UiButton
          variant="ghost"
          @click="confirmClear = false"
        >
          Cancelar
        </UiButton>
        <UiButton
          variant="danger"
          :loading="clearing"
          @click="clearHistory"
        >
          Apagar histórico
        </UiButton>
      </template>
    </UiDialog>
  </div>
</template>

<style scoped>
.library {
  display: grid;
  gap: var(--space-5);
}

.page-head {
  display: grid;
  gap: var(--space-4);
}

.page-head h1 {
  margin: 0;
}

/* section links drawn as tabs */
.sections {
  display: flex;
  gap: var(--space-1);
  border-bottom: var(--border-width) solid var(--border);
  overflow-x: auto;
  scrollbar-width: none;
}

.section-link {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  min-height: var(--control-h);
  padding: 0 var(--space-3);
  margin-bottom: calc(var(--border-width) * -1);
  border-bottom: 3px solid transparent;
  color: var(--muted);
  font-weight: var(--weight-semibold);
  text-decoration: none;
  white-space: nowrap;
}

.section-link[aria-current='page'] {
  border-color: var(--accent);
  color: var(--fg);
}

.section-link:hover {
  color: var(--fg);
}

.toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
}

.toolbar p {
  margin: 0;
}

.chips {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}

.chips > * {
  flex: none;
  white-space: nowrap;
}

.sort {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.sort .label {
  margin: 0;
  font-size: var(--text-sm);
  color: var(--muted);
}

.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(9.5rem, 1fr));
  gap: var(--space-6) var(--space-4);
  margin: 0;
  padding: 0;
  list-style: none;
}

/* --- history ----------------------------------------------------------------- */
.history,
.history-skeleton {
  display: grid;
  gap: var(--space-6);
}

.history-skeleton {
  gap: var(--space-2);
}

.day {
  margin: 0 0 var(--space-2);
  font-size: var(--text-sm);
  font-weight: var(--weight-semibold);
  color: var(--muted);
  text-transform: uppercase;
  letter-spacing: var(--tracking-wide);
}

.history ol {
  display: grid;
  margin: 0;
  padding: 0;
  list-style: none;
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface);
  overflow: hidden;
}

.history li + li {
  border-top: var(--border-width) solid var(--border);
}

.entry {
  position: relative;
  display: grid;
  grid-template-columns: auto 1fr;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-3) var(--space-4);
  color: inherit;
  text-decoration: none;
}

.thumb {
  width: 2.75rem;
  border-radius: var(--radius-xs);
}

.text {
  display: grid;
  min-width: 0;
  line-height: var(--leading-snug);
}

.text > * {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.meta {
  font-size: var(--text-sm);
  color: var(--muted);
}

.bar {
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
  height: var(--space-0-5);
}

.bar span {
  display: block;
  height: 100%;
  background: var(--accent);
}

.entry:hover {
  background: var(--surface-2);
}

.more {
  display: grid;
  justify-items: center;
  margin-top: var(--space-6);
}

@media (width < 640px) {
  .grid {
    grid-template-columns: repeat(auto-fill, minmax(7.5rem, 1fr));
    gap: var(--space-5) var(--space-3);
  }

  .toolbar {
    display: grid;
    justify-content: stretch;
  }

  /* one scrollable row, edge to edge */
  .chips {
    min-width: 0;
    flex-wrap: nowrap;
    overflow-x: auto;
    margin-inline: calc(var(--container-gutter) * -1);
    padding-inline: var(--container-gutter);
    scrollbar-width: none;
  }
}

/* phones: tighter, so most sections fit without scrolling */
@media (width < 480px) {
  .section-link {
    flex: 1 0 auto;
    justify-content: center;
    gap: var(--space-1);
    padding-inline: var(--space-1);
    font-size: var(--text-sm);
  }

  .section-link > svg {
    display: none;
  }
}
</style>
