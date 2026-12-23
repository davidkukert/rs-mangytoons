<script setup lang="ts">
import { CALENDAR } from '~/graphql/operations'
import type { ScheduledChapter } from '~/graphql/types'
import { byDay, releaseLine } from '~/utils/calendar'

/** Chapters that come out in the next seven days. */
useHead({ title: 'Calendário — Mangytoons' })
const api = useApi()
const { data, error, pending, refresh } = useAsync(async () => (await api.request<{ releaseCalendar: ScheduledChapter[] }>(CALENDAR)).releaseCalendar)
const days = computed(() => byDay(data.value ?? []))
</script>

<template>
  <div class="page">
    <header>
      <h1>Calendário</h1>
      <p class="muted">
        Capítulos que saem nos próximos 7 dias, no horário do seu aparelho. As datas podem mudar.
      </p>
    </header>
    <StateBlock
      :pending="pending && !data"
      :error="error"
      :empty="!!data && !days.length"
      @retry="refresh"
    >
      <template #empty>
        <UiEmptyState
          title="Nada agendado para esta semana"
          description="Nem toda obra divulga as datas. Os capítulos novos sempre aparecem no início."
        >
          <UiButton to="/catalogo?ordem=LATEST_CHAPTER">
            Ver novos capítulos
          </UiButton>
        </UiEmptyState>
      </template>
      <section
        v-for="d in days"
        :key="d.key"
        :aria-labelledby="`d-${d.key}`"
      >
        <h2 :id="`d-${d.key}`">
          {{ d.label }}
        </h2>
        <ul>
          <li
            v-for="c in d.items"
            :key="`${c.work.id}-${c.displayNumber}`"
          >
            <WorkCard
              :work="c.work"
              :subtitle="releaseLine(c)"
              variant="wide"
            />
          </li>
        </ul>
      </section>
    </StateBlock>
  </div>
</template>

<style scoped>
.page {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-8);
}

h1 {
  margin: 0;
}

header p {
  margin: var(--space-1) 0 0;
}

section + section {
  margin-top: var(--space-8);
}

h2 {
  margin: 0 0 var(--space-3);
  font-size: var(--text-xl);
}

ul {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 20rem), 1fr));
  gap: var(--space-4);
  margin: 0;
  padding: 0;
  list-style: none;
}
</style>
