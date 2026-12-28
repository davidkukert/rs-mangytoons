<script setup lang="ts">
import { LayoutGrid, List, SearchX, SlidersHorizontal } from 'lucide-vue-next'
import { CATALOG, CREATOR_NAME, TAXONOMIES } from '~/graphql/operations'
import type { Connection, Term, WorkCard } from '~/graphql/types'
import type { PlaceAds } from '~/utils/ads'

useHead({ title: 'Catálogo — Mangytoons' })
const api = useApi()
const route = useRoute()
const router = useRouter()

const asList = (v: unknown): string[] => (Array.isArray(v) ? v : v ? [v] : []).filter((x): x is string => typeof x === 'string')

// filters live in the URL so results can be shared and survive reloads
const search = ref(typeof route.query.q === 'string' ? route.query.q : '')
const sort = computed(() => (typeof route.query.ordem === 'string' && route.query.ordem in SORT_LABEL ? route.query.ordem : 'UPDATED_DESC'))
const types = computed(() => asList(route.query.tipo))
const statuses = computed(() => asList(route.query.status))
// ids only: a malformed value from an old or edited link would fail the whole query
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i
const genres = computed(() => asList(route.query.genero).filter(id => UUID.test(id)))
const without = computed(() => asList(route.query.sem).filter(id => UUID.test(id) && !genres.value.includes(id)))
// an author/artist comes from the work page
const tags = computed(() => asList(route.query.tag).filter(id => UUID.test(id)))
const creator = computed(() => (typeof route.query.autor === 'string' && UUID.test(route.query.autor) ? route.query.autor : undefined))

const group = computed(() => (typeof route.query.grupo === 'string' && UUID.test(route.query.grupo) ? route.query.grupo : ''))

function setQuery(patch: Record<string, string | string[] | undefined>) {
  const merged = { ...route.query, ...patch }
  const query = Object.fromEntries(
    Object.entries(merged).filter(([, v]) => !(v === undefined || v === '' || (Array.isArray(v) && !v.length))),
  )
  router.replace({ query })
}

function toggle(key: 'tipo' | 'status' | 'genero', current: string[], value: string) {
  setQuery({
    [key]: current.includes(value) ? current.filter(v => v !== value) : [...current, value],
    // a genre is either wanted or not
    ...(key === 'genero' ? { sem: without.value.filter(v => v !== value) } : {}),
  })
}

let debounce: ReturnType<typeof setTimeout> | undefined
watch(search, (v) => {
  clearTimeout(debounce)
  debounce = setTimeout(() => setQuery({ q: v.trim() || undefined }), 350)
})
watch(() => route.query.q, (q) => {
  if (typeof q === 'string' && q !== search.value.trim()) search.value = q
  if (q === undefined && search.value.trim()) search.value = ''
})

const taxonomies = useAsync(() => api.request<{ genres: Term[], tags: Term[], groups: { nodes: { id: string, name: string }[] } }>(TAXONOMIES))
const creatorInfo = useAsync(
  () => creator.value ? api.request<{ creator: { id: string, name: string } | null }>(CREATOR_NAME, { id: creator.value }).catch(() => null) : Promise.resolve(null),
  { watch: [creator] },
)

const works = ref<WorkCard[]>([])
const total = ref(0)
const cursor = ref<string | null>(null)
const hasMore = ref(false)
const loadingMore = ref(false)

const filter = computed(() => ({
  search: typeof route.query.q === 'string' ? route.query.q : undefined,
  types: types.value.length ? types.value : undefined,
  statuses: statuses.value.length ? statuses.value : undefined,
  genreIds: genres.value.length ? genres.value : undefined,
  withoutGenreIds: without.value.length ? without.value : undefined,
  tagIds: tags.value.length ? tags.value : undefined,
  creatorId: creator.value,
  groupId: group.value || undefined,
}))

// the same one while the person filters
const { adFor } = useAds()
const promo = shallowRef<PlaceAds | null>(null)
const promoReady = adFor('CATALOG')

const first = useAsync(async () => {
  const [d, ad] = await Promise.all([api.request<{ works: Connection<WorkCard> }>(CATALOG, { filter: filter.value, sort: sort.value }), promoReady])
  return { ad, page: d.works }
}, { watch: [filter, sort], key: `catalog:${route.fullPath}` })
watch(first.data, (d) => {
  if (!d) return
  promo.value = d.ad
  works.value = [...d.page.nodes]
  total.value = d.page.totalCount
  cursor.value = d.page.pageInfo.endCursor
  hasMore.value = d.page.pageInfo.hasNextPage
}, { immediate: true, flush: 'sync' })

const moreError = ref<unknown>(null)
async function loadMore() {
  loadingMore.value = true
  moreError.value = null
  try {
    const d = await api.request<{ works: Connection<WorkCard> }>(CATALOG, { filter: filter.value, sort: sort.value, after: cursor.value })
    works.value.push(...d.works.nodes)
    cursor.value = d.works.pageInfo.endCursor
    hasMore.value = d.works.pageInfo.hasNextPage
  }
  catch (e) {
    moreError.value = e
  }
  finally {
    loadingMore.value = false
  }
}

const hasFilters = computed(() => !!(filter.value.search || types.value.length || statuses.value.length || genres.value.length || without.value.length || tags.value.length || creator.value || group.value))
const filterCount = computed(() => types.value.length + statuses.value.length + genres.value.length + without.value.length + tags.value.length + (creator.value ? 1 : 0) + (group.value ? 1 : 0) + (filter.value.search ? 1 : 0))

function clearSearch() {
  search.value = ''
  setQuery({ q: undefined })
}

function clearAll() {
  search.value = ''
  setQuery({ q: undefined, tipo: undefined, status: undefined, genero: undefined, sem: undefined, tag: undefined, autor: undefined, grupo: undefined })
}

const genreOptions = computed(() => taxonomies.data.value?.genres ?? [])
const tagOptions = computed(() => taxonomies.data.value?.tags ?? [])
const groupOptions = computed(() => taxonomies.data.value?.groups.nodes ?? [])
const genreName = (id: string) => genreOptions.value.find(g => g.id === id)?.name ?? 'Gênero'

/** Active filters as removable chips above the results. */
const activeChips = computed(() => [
  ...(filter.value.search ? [{ key: 'q', label: `“${filter.value.search}”`, remove: clearSearch }] : []),
  ...types.value.map(t => ({ key: `t-${t}`, label: WORK_TYPE_LABEL[t] ?? t, remove: () => toggle('tipo', types.value, t) })),
  ...statuses.value.map(st => ({ key: `s-${st}`, label: WORK_STATUS_LABEL[st] ?? st, remove: () => toggle('status', statuses.value, st) })),
  ...genres.value.map(g => ({ key: `g-${g}`, label: genreName(g), remove: () => toggle('genero', genres.value, g) })),
  ...without.value.map(g => ({ key: `sem-${g}`, label: `Sem ${genreName(g)}`, remove: () => setQuery({ sem: without.value.filter(x => x !== g) }) })),
  ...tags.value.map(t => ({ key: `tag-${t}`, label: `#${tagOptions.value.find(x => x.id === t)?.name ?? 'tag'}`, remove: () => setQuery({ tag: tags.value.filter(x => x !== t) }) })),
  ...(creator.value ? [{ key: 'autor', label: `Por ${creatorInfo.data.value?.creator?.name ?? 'autor(a)'}`, remove: () => setQuery({ autor: undefined }) }] : []),
  ...(group.value ? [{ key: 'grupo', label: `Traduzido por ${groupOptions.value.find(g => g.id === group.value)?.name ?? 'grupo'}`, remove: () => setQuery({ grupo: undefined }) }] : []),
])

// grid or list, kept in the URL like the filters
const view = computed<'grid' | 'list'>(() => (route.query.vista === 'lista' ? 'list' : 'grid'))
const setView = (v: 'grid' | 'list') => setQuery({ vista: v === 'list' ? 'lista' : undefined })

const sortOptions = Object.entries(SORT_LABEL).map(([value, label]) => ({ value, label }))
const sortModel = computed({
  get: () => sort.value,
  set: (v: string | null) => setQuery({ ordem: v && v !== 'UPDATED_DESC' ? v : undefined }),
})

// wide screens: a collapsible sidebar; narrow ones: a drawer
const wide = ref(true)
const sidebarOpen = ref(true)
const drawerOpen = ref(false)
let mq: MediaQueryList | undefined
const onMq = () => {
  wide.value = !!mq?.matches
  if (wide.value) drawerOpen.value = false
}
onMounted(() => {
  mq = matchMedia('(width >= 1024px)')
  onMq()
  mq.addEventListener('change', onMq)
})
onBeforeUnmount(() => mq?.removeEventListener('change', onMq))

function onFiltersButton() {
  if (wide.value) sidebarOpen.value = !sidebarOpen.value
  else drawerOpen.value = true
}
</script>

<template>
  <div>
    <h1>Catálogo</h1>

    <div
      class="layout"
      :class="{ 'with-sidebar': wide && sidebarOpen }"
    >
      <aside
        v-if="wide && sidebarOpen"
        id="filtros"
        class="sidebar"
        aria-label="Filtros"
      >
        <CatalogFilters
          v-model:search="search"
          :types="types"
          :statuses="statuses"
          :genres="genres"
          :without="without"
          :tags="tags"
          :genre-options="genreOptions"
          :tag-options="tagOptions"
          :group="group"
          :group-options="groupOptions"
          @update:without="v => setQuery({ sem: v })"
          @update:tags="v => setQuery({ tag: v })"
          @update:group="v => setQuery({ grupo: v || undefined })"
          @toggle="(k, v) => toggle(k, k === 'tipo' ? types : k === 'status' ? statuses : genres, v)"
        />
      </aside>

      <div class="results">
        <div class="toolbar">
          <button
            class="btn btn-sm"
            type="button"
            :aria-expanded="wide ? sidebarOpen : drawerOpen"
            :aria-controls="wide ? 'filtros' : undefined"
            @click="onFiltersButton"
          >
            <SlidersHorizontal
              :size="16"
              aria-hidden="true"
            />
            {{ wide && sidebarOpen ? 'Ocultar filtros' : 'Filtros' }}
            <span
              v-if="filterCount"
              class="badge badge-solid"
            >{{ filterCount }}<span class="sr-only"> ativos</span></span>
          </button>
          <p
            class="count"
            aria-live="polite"
          >
            <template v-if="!first.pending.value && !first.error.value">
              {{ total }} {{ total === 1 ? 'obra encontrada' : 'obras encontradas' }}
            </template>
          </p>
          <div class="sort">
            <label
              class="label"
              for="ordem"
            >Ordenar</label>
            <UiSelect
              id="ordem"
              v-model="sortModel"
              :options="sortOptions"
              size="sm"
            />
          </div>
          <div
            class="views"
            role="group"
            aria-label="Visualização"
          >
            <button
              class="btn btn-ghost btn-icon btn-sm"
              type="button"
              aria-label="Grade"
              :aria-pressed="view === 'grid'"
              @click="setView('grid')"
            >
              <LayoutGrid
                :size="18"
                aria-hidden="true"
              />
            </button>
            <button
              class="btn btn-ghost btn-icon btn-sm"
              type="button"
              aria-label="Lista"
              :aria-pressed="view === 'list'"
              @click="setView('list')"
            >
              <List
                :size="18"
                aria-hidden="true"
              />
            </button>
          </div>
        </div>

        <div
          v-if="activeChips.length"
          class="active"
        >
          <span class="sr-only">Filtros ativos:</span>
          <UiChip
            v-for="c in activeChips"
            :key="c.key"
            removable
            :remove-label="`Remover filtro ${c.label}`"
            @remove="c.remove"
          >
            {{ c.label }}
          </UiChip>
          <button
            class="btn btn-link btn-sm"
            type="button"
            @click="clearAll"
          >
            Limpar tudo
          </button>
        </div>

        <h2 class="sr-only">
          Resultados
        </h2>
        <div :aria-busy="first.pending.value">
          <WorkGrid
            v-if="first.pending.value"
            :works="[]"
            :view="view"
            :skeletons="12"
          />
          <StateBlock
            v-else-if="first.error.value"
            :error="first.error.value"
            @retry="first.refresh"
          />
          <UiEmptyState
            v-else-if="!works.length"
            :icon="SearchX"
            title="Nenhuma obra encontrada"
            :description="hasFilters ? 'Tente remover alguns filtros ou buscar por outro termo.' : 'O catálogo ainda está vazio.'"
          >
            <UiButton
              v-if="hasFilters"
              @click="clearAll"
            >
              Limpar filtros
            </UiButton>
          </UiEmptyState>
          <template v-else>
            <AdSlot
              class="promo"
              :ads="promo"
              position="CATALOG"
            />
            <WorkGrid
              :works="works"
              :view="view"
              :eager="view === 'grid' ? 6 : 0"
            />
            <div class="more">
              <p
                v-if="moreError"
                class="field-error"
                role="alert"
              >
                {{ errorMessage(moreError) }}
              </p>
              <UiButton
                v-if="hasMore"
                :loading="loadingMore"
                @click="loadMore"
              >
                Carregar mais
              </UiButton>
            </div>
          </template>
        </div>
      </div>
    </div>

    <UiDrawer
      v-if="!wide"
      v-model:open="drawerOpen"
      title="Filtros"
      side="bottom"
    >
      <CatalogFilters
        v-model:search="search"
        :types="types"
        :statuses="statuses"
        :genres="genres"
        :without="without"
        :tags="tags"
        :genre-options="genreOptions"
        :tag-options="tagOptions"
        :group="group"
        :group-options="groupOptions"
        @update:without="v => setQuery({ sem: v })"
        @update:tags="v => setQuery({ tag: v })"
        @update:group="v => setQuery({ grupo: v || undefined })"
        @toggle="(k, v) => toggle(k, k === 'tipo' ? types : k === 'status' ? statuses : genres, v)"
      />
      <template #footer>
        <UiButton
          v-if="hasFilters"
          variant="ghost"
          @click="clearAll"
        >
          Limpar tudo
        </UiButton>
        <UiButton
          variant="primary"
          @click="drawerOpen = false"
        >
          Ver {{ total }} {{ total === 1 ? 'obra' : 'obras' }}
        </UiButton>
      </template>
    </UiDrawer>
  </div>
</template>

<style scoped>
.promo {
  margin-bottom: var(--space-6);
}

.layout {
  display: grid;
  gap: var(--space-8);
}

.layout.with-sidebar {
  grid-template-columns: 17rem minmax(0, 1fr);
  align-items: start;
}

/* a page drawn by the server doesn't know the screen: on a phone, no sidebar from the start */
@media (width < 1024px) {
  .layout.with-sidebar {
    grid-template-columns: none;
  }

  .layout.with-sidebar .sidebar {
    display: none;
  }
}

.sidebar {
  position: sticky;
  top: calc(var(--header-h) + var(--space-4));
  max-height: calc(100dvh - var(--header-h) - var(--space-8));
  overflow-y: auto;
  padding: var(--space-5);
  border-radius: var(--radius-lg);
  background: var(--surface);
  border: var(--border-width) solid var(--border);
}

.results {
  min-width: 0;
}

.toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-3) var(--space-4);
  margin-bottom: var(--space-4);
}

.count {
  margin: 0;
  flex: 1 1 auto;
  color: var(--muted);
  font-size: var(--text-sm);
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

.views {
  display: flex;
  gap: var(--space-0-5);
  padding: var(--space-0-5);
  border-radius: var(--radius-md);
  background: var(--surface-2);
}

.views .btn[aria-pressed='true'] {
  background: var(--surface);
  color: var(--fg);
  box-shadow: var(--shadow-sm);
}

.active {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-2);
  margin-bottom: var(--space-5);
}

.more {
  display: grid;
  justify-items: center;
  gap: var(--space-2);
  margin-top: var(--space-8);
}

@media (width < 640px) {
  .count {
    order: 3;
    flex-basis: 100%;
  }
}

/* phones: filters and view in one line, the order below using the whole width */
@media (width < 480px) {
  .views {
    margin-left: auto;
  }

  .sort {
    order: 2;
    flex: 1 1 100%;
  }

  .sort > :last-child {
    flex: 1;
  }
}
</style>
