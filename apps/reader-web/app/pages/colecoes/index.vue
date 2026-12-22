<script setup lang="ts">
import { ListPlus, Search } from 'lucide-vue-next'
import { PUBLIC_LISTS, TEAM_COLLECTIONS } from '~/graphql/operations'
import type { Connection, CoverImage, PublicListCard } from '~/graphql/types'

/** Collections of the team on top, public lists of the readers below. */
useHead({ title: 'Coleções — Mangytoons' })
const api = useApi()
const route = useRoute()
const router = useRouter()
const { signedIn } = useSession()

interface TeamCollection { id: string, slug: string, title: string, workCount: number, works: { id: string, title: string, cover: CoverImage | null }[] }
const team = useAsync(() => api.request<{ collections: TeamCollection[], publicListsEnabled: boolean }>(TEAM_COLLECTIONS))
const collections = computed(() => team.data.value?.collections ?? [])

const SORTS = [{ value: 'RECENT', label: 'Mais recentes' }, { value: 'MOST_LIKED', label: 'Mais curtidas' }]
const sort = computed({
  get: () => (route.query.ordem === 'curtidas' ? 'MOST_LIKED' : 'RECENT'),
  set: (v: string | null) => void router.replace({ query: { ...route.query, ordem: v === 'MOST_LIKED' ? 'curtidas' : undefined } }),
})
const name = computed(() => (typeof route.query.q === 'string' ? route.query.q : ''))
const search = ref(name.value)
watch(name, v => search.value.trim() !== v && (search.value = v))
let debounce: ReturnType<typeof setTimeout> | undefined
watch(search, (v) => {
  clearTimeout(debounce)
  debounce = setTimeout(() => void router.replace({ query: { ...route.query, q: v.trim() || undefined } }), 350)
})
onBeforeUnmount(() => clearTimeout(debounce))

const lists = useMore<PublicListCard>(async after =>
  (await api.request<{ publicLists: Connection<PublicListCard> }>(PUBLIC_LISTS, { q: name.value || null, s: sort.value, after })).publicLists, [name, sort])
</script>

<template>
  <div class="page">
    <header>
      <h1>Coleções</h1>
      <p class="muted">
        Obras reunidas pela equipe e listas feitas por quem lê.
      </p>
    </header>

    <section
      v-if="team.pending.value || team.error.value || collections.length"
      aria-labelledby="h-equipe"
    >
      <h2 id="h-equipe">
        Escolhas da equipe
      </h2>
      <StateBlock
        :pending="team.pending.value && !team.data.value"
        :error="team.error.value"
        @retry="team.refresh"
      >
        <ul class="grid">
          <li
            v-for="c in collections"
            :key="c.id"
          >
            <ListCard
              :to="`/colecoes/${c.slug}`"
              :title="c.title"
              :covers="c.works"
              :meta="workCountLabel(c.workCount)"
            />
          </li>
        </ul>
      </StateBlock>
    </section>

    <section
      v-if="team.data.value?.publicListsEnabled ?? true"
      aria-labelledby="h-leitores"
    >
      <div class="section-head">
        <h2 id="h-leitores">
          Listas dos leitores
        </h2>
        <UiButton
          v-if="signedIn"
          size="sm"
          :icon="ListPlus"
          :to="{ path: '/biblioteca', query: { aba: 'listas' } }"
        >
          Minhas listas
        </UiButton>
      </div>
      <div class="tools">
        <UiField
          label="Buscar pelo nome"
          class="search"
        >
          <UiInput
            v-model="search"
            type="search"
            maxlength="80"
            autocomplete="off"
          />
        </UiField>
        <UiField label="Ordenar">
          <UiSelect
            v-model="sort"
            :options="SORTS"
          />
        </UiField>
      </div>
      <p
        class="sr-only"
        role="status"
      >
        {{ lists.pending.value ? '' : lists.total.value === 1 ? '1 lista encontrada' : `${lists.total.value} listas encontradas` }}
      </p>
      <StateBlock
        :pending="lists.pending.value && !lists.items.value.length"
        :error="lists.error.value"
        @retry="lists.refresh"
      >
        <UiEmptyState
          v-if="!lists.items.value.length"
          :icon="name ? Search : ListPlus"
          :title="name ? `Nenhuma lista com “${name}”` : 'Nenhuma lista pública ainda'"
          :description="name ? 'Tente outra palavra do nome.' : 'Crie uma lista na sua biblioteca e torne-a pública para ela aparecer aqui.'"
        />
        <template v-else>
          <ul
            class="grid"
            aria-label="Listas dos leitores"
          >
            <li
              v-for="l in lists.items.value"
              :key="l.id"
            >
              <ListCard
                :to="`/listas/${l.id}`"
                :title="l.title"
                :covers="l.previews"
                :meta="publicListMeta(l)"
              />
            </li>
          </ul>
          <UiButton
            v-if="lists.hasMore.value"
            class="more"
            :loading="lists.loadingMore.value"
            @click="lists.loadMore"
          >
            Carregar mais
          </UiButton>
        </template>
      </StateBlock>
    </section>
  </div>
</template>

<style scoped>
.page {
  display: grid;
  gap: var(--space-8);
}

header h1 {
  margin: 0 0 var(--space-1);
}

header p {
  margin: 0;
}

h2 {
  margin: 0 0 var(--space-4);
  font-size: var(--text-xl);
}

.section-head {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2) var(--space-4);
  align-items: center;
  justify-content: space-between;
  margin-bottom: var(--space-4);
}

.section-head h2 {
  margin: 0;
}

.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 16rem), 1fr));
  gap: var(--space-4);
  margin: 0;
  padding: 0;
  list-style: none;
}

.tools {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
  margin-bottom: var(--space-4);
}

.tools .field {
  margin: 0;
}

.tools .search {
  flex: 1 1 14rem;
  max-width: 28rem;
}

.more {
  margin-top: var(--space-4);
}
</style>
