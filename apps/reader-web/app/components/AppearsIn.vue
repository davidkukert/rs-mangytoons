<script setup lang="ts">
import { APPEARS_IN } from '~/graphql/operations'
import type { Connection, PublicListCard } from '~/graphql/types'

/** Collections of the team and the most liked public lists that have the work. */
const props = defineProps<{ workId: string }>()
const api = useApi()
const { data } = useAsync(
  () => api.request<{ collections: { id: string, slug: string, title: string }[], publicLists: Connection<Pick<PublicListCard, 'id' | 'title' | 'owner'>> }>(APPEARS_IN, { w: props.workId }),
  { watch: [() => props.workId] },
)
const links = computed(() => [
  ...(data.value?.collections ?? []).map(c => ({ id: c.id, to: `/colecoes/${c.slug}`, title: c.title, note: 'Coleção' })),
  ...(data.value?.publicLists.nodes ?? []).map(l => ({ id: l.id, to: `/listas/${l.id}`, title: l.title, note: `Lista de ${l.owner}` })),
])
</script>

<template>
  <section
    v-if="links.length"
    aria-labelledby="h-aparece"
  >
    <h2 id="h-aparece">
      Aparece em
    </h2>
    <ul>
      <li
        v-for="l in links"
        :key="l.id"
      >
        <NuxtLink :to="l.to">
          <strong>{{ l.title }}</strong>
          <span>{{ l.note }}</span>
        </NuxtLink>
      </li>
    </ul>
  </section>
</template>

<style scoped>
h2 {
  margin: 0 0 var(--space-3);
  font-size: var(--text-xl);
}

ul {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 14rem), 1fr));
  gap: var(--space-3);
  margin: 0;
  padding: 0;
  list-style: none;
}

a {
  display: grid;
  height: 100%;
  padding: var(--space-3);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-md);
  color: inherit;
  text-decoration: none;
  overflow-wrap: anywhere;
}

a:hover {
  border-color: var(--accent);
}

span {
  color: var(--muted);
  font-size: var(--text-sm);
}
</style>
