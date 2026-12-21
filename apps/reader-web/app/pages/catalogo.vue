<script setup lang="ts">
import { CATALOG, TAXONOMIES } from '~/graphql/operations'
import type { Connection, Term, WorkCard } from '~/graphql/types'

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
const genres = computed(() => asList(route.query.genero))

function setQuery(patch: Record<string, string | string[] | undefined>) {
  const merged = { ...route.query, ...patch }
  const query = Object.fromEntries(
    Object.entries(merged).filter(([, v]) => !(v === undefined || v === '' || (Array.isArray(v) && !v.length))),
  )
  router.replace({ query })
}

function toggle(key: 'tipo' | 'status' | 'genero', current: string[], value: string) {
  setQuery({ [key]: current.includes(value) ? current.filter(v => v !== value) : [...current, value] })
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

const taxonomies = useAsync(() => api.request<{ genres: Term[] }>(TAXONOMIES))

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
}))

const first = useAsync(async () => {
  const d = await api.request<{ works: Connection<WorkCard> }>(CATALOG, { filter: filter.value, sort: sort.value })
  works.value = d.works.nodes
  total.value = d.works.totalCount
  cursor.value = d.works.pageInfo.endCursor
  hasMore.value = d.works.pageInfo.hasNextPage
  return true
}, { watch: [filter, sort] })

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

const hasFilters = computed(() => !!(filter.value.search || types.value.length || statuses.value.length || genres.value.length))
</script>

<template>
  <div>
    <h1>Catálogo</h1>
    <section
      class="filters card"
      aria-label="Filtros"
    >
      <div class="row top">
        <div class="field grow">
          <label for="q">Buscar por título</label>
          <input
            id="q"
            v-model="search"
            class="input"
            type="search"
            maxlength="200"
            placeholder="Ex.: dragão"
          >
        </div>
        <div class="field">
          <label for="ordem">Ordenar por</label>
          <select
            id="ordem"
            class="input"
            :value="sort"
            @change="setQuery({ ordem: ($event.target as HTMLSelectElement).value })"
          >
            <option
              v-for="(label, key) in SORT_LABEL"
              :key="key"
              :value="key"
            >
              {{ label }}
            </option>
          </select>
        </div>
      </div>
      <fieldset>
        <legend>Tipo</legend>
        <div class="row">
          <button
            v-for="(label, key) in WORK_TYPE_LABEL"
            :key="key"
            class="chip"
            type="button"
            :aria-pressed="types.includes(key)"
            @click="toggle('tipo', types, key)"
          >
            {{ label }}
          </button>
        </div>
      </fieldset>
      <fieldset>
        <legend>Situação</legend>
        <div class="row">
          <button
            v-for="(label, key) in WORK_STATUS_LABEL"
            :key="key"
            class="chip"
            type="button"
            :aria-pressed="statuses.includes(key)"
            @click="toggle('status', statuses, key)"
          >
            {{ label }}
          </button>
        </div>
      </fieldset>
      <fieldset v-if="taxonomies.data.value?.genres.length">
        <legend>Gêneros</legend>
        <div class="row">
          <button
            v-for="g in taxonomies.data.value.genres"
            :key="g.id"
            class="chip"
            type="button"
            :aria-pressed="genres.includes(g.id)"
            @click="toggle('genero', genres, g.id)"
          >
            {{ g.name }}
          </button>
        </div>
      </fieldset>
      <button
        v-if="hasFilters"
        class="btn btn-sm btn-ghost"
        type="button"
        @click="search = ''; router.replace({ query: {} })"
      >
        Limpar filtros
      </button>
    </section>

    <p
      class="muted"
      aria-live="polite"
    >
      <template v-if="!first.pending.value && !first.error.value">
        {{ total }} {{ total === 1 ? 'obra encontrada' : 'obras encontradas' }}
      </template>
    </p>
    <StateBlock
      :pending="first.pending.value"
      :error="first.error.value"
      :empty="!works.length"
      empty-text="Nenhuma obra encontrada com esses filtros."
      @retry="first.refresh"
    >
      <WorkGrid :works="works" />
      <div class="more">
        <p
          v-if="moreError"
          class="field-error"
          role="alert"
        >
          {{ errorMessage(moreError) }}
        </p>
        <button
          v-if="hasMore"
          class="btn"
          :disabled="loadingMore"
          @click="loadMore"
        >
          {{ loadingMore ? 'Carregando…' : 'Carregar mais' }}
        </button>
      </div>
    </StateBlock>
  </div>
</template>

<style scoped>
.filters {
  display: grid;
  gap: 0.75rem;
  margin-bottom: 1rem;
}

.top {
  align-items: end;
}

.grow {
  flex: 1 1 16rem;
}

.field {
  margin: 0;
}

fieldset {
  border: 0;
  padding: 0;
  margin: 0;
}

legend {
  font-weight: 600;
  margin-bottom: 0.35rem;
}

.more {
  display: grid;
  justify-items: center;
  margin-top: 1.5rem;
}
</style>
