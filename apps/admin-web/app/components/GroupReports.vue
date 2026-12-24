<script setup lang="ts">
import { CLOSE_GROUP_REPORTS, GROUP_REPORTS } from '~/graphql/operations'

/** What readers said is wrong with groups, and takedowns that repeat: one card for each group. */
interface Report { reason: string, details: string, createdAt: string, group: { id: string, name: string } | null }
const REASON: Record<string, string> = {
  LINK: 'Link perigoso ou enganoso',
  IMPERSONATION: 'Finge ser outro grupo',
  CONTENT: 'Nome, texto ou imagem ofensivos',
  OTHER: 'Outro motivo',
}
const api = useApi()
const { refresh } = usePendingCounts()
const list = useAsync(() => api.request<{ groupReports: Report[], groupsTakenDownAgain: { id: string, name: string, takedowns: number }[] }>(GROUP_REPORTS))
const groups = computed(() => {
  const by = new Map<string, { id: string, name: string, takedowns: number, reports: Report[] }>()
  for (const g of list.data.value?.groupsTakenDownAgain ?? []) by.set(g.id, { ...g, reports: [] })
  for (const r of list.data.value?.groupReports ?? []) {
    if (!r.group) continue
    const g = by.get(r.group.id) ?? { ...r.group, takedowns: 0, reports: [] }
    g.reports.push(r)
    by.set(g.id, g)
  }
  return [...by.values()]
})
const close = (id: string) => withFeedback(async () => {
  await api.request(CLOSE_GROUP_REPORTS, { id })
  await list.refresh()
  void refresh()
}, 'Encerrado.')
</script>

<template>
  <section aria-labelledby="h-denuncias">
    <h2 id="h-denuncias">
      Denúncias e retiradas
    </h2>
    <StateBlock
      :pending="list.pending.value && !list.data.value"
      :error="list.data.value ? null : list.error.value"
      @retry="list.refresh"
    >
      <p
        v-if="!groups.length"
        class="muted"
      >
        Nenhum grupo denunciado ou com retiradas repetidas.
      </p>
      <ul v-else>
        <li
          v-for="g in groups"
          :key="g.id"
          class="card"
        >
          <h3>
            <NuxtLink :to="`/grupos/${g.id}`">
              {{ g.name }}
            </NuxtLink>
          </h3>
          <p v-if="g.takedowns">
            <strong>{{ g.takedowns }} retiradas por direitos autorais em um ano.</strong> Avalie suspender o grupo.
          </p>
          <p
            v-for="(r, i) in g.reports"
            :key="i"
          >
            {{ REASON[r.reason] ?? r.reason }}{{ r.details ? `: ${r.details}` : '' }} <span class="muted">({{ relativeTime(r.createdAt) }})</span>
          </p>
          <p class="muted">
            Na página do grupo você remove os links ou o suspende.
          </p>
          <div>
            <UiButton
              size="sm"
              @click="close(g.id)"
            >
              Encerrar<span class="sr-only"> o caso de {{ g.name }}</span>
            </UiButton>
          </div>
        </li>
      </ul>
    </StateBlock>
  </section>
</template>

<style scoped>
section,
ul,
li {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-3);
}

h2,
h3,
p,
ul {
  margin: 0;
}

ul {
  padding: 0;
  list-style: none;
}

li {
  gap: var(--space-2);
  overflow-wrap: anywhere;
}
</style>
