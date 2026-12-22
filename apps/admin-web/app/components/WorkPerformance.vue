<script setup lang="ts">
import { BookMarked, Heart, Star, UsersRound } from 'lucide-vue-next'
import { WORK_INSIGHTS } from '~/graphql/operations'
import { dropOffs, percent, type WorkInsights } from '~/utils/insights'

/**
 * How a work is doing: readers, library, ratings and, chapter by chapter, who
 * arrives, who finishes and who stopped there.
 */
const props = defineProps<{ workId: string }>()

const api = useApi()
const { can } = useSession()
const { data, pending, error, refresh } = useAsync(() => api.request<{ workInsights: WorkInsights }>(WORK_INSIGHTS, { w: props.workId }))
const insights = computed(() => data.value?.workInsights ?? null)

const n = (v: number) => v.toLocaleString('pt-BR')
const tiles = computed(() => {
  const i = insights.value
  if (!i) return []
  return [
    { label: 'Leitores', icon: UsersRound, value: n(i.readers), note: `${n(i.readersLast30Days)} nos últimos 30 dias` },
    { label: 'Favoritos', icon: Heart, value: n(i.favorites), note: `${percent(i.favorites, i.readers)}% de quem leu` },
    { label: 'Na biblioteca', icon: BookMarked, value: n(i.library.total), note: `${n(i.library.reading)} lendo · ${n(i.library.dropped)} abandonaram` },
    { label: 'Nota média', icon: Star, value: i.ratingAverage === null ? '—' : formatRating(i.ratingAverage), note: ratingNote(i) },
  ]
})
function ratingNote(i: WorkInsights): string {
  if (!i.ratingCount) return 'Nenhuma nota ainda'
  const count = i.ratingCount === 1 ? '1 nota' : `${n(i.ratingCount)} notas`
  return i.ratingCount < MIN_RATINGS ? `${count} · leitores veem a partir de ${MIN_RATINGS}` : count
}

const worst = computed(() => dropOffs(insights.value?.chapters ?? []))
const mostReaders = computed(() => Math.max(1, ...(insights.value?.chapters ?? []).map(c => c.readers)))
/** highest score first */
const scores = computed(() => (insights.value?.ratingDistribution ?? []).map((count, i) => ({ score: i + 1, count })).reverse())
const mostRatings = computed(() => Math.max(1, ...scores.value.map(s => s.count)))

const COLUMNS: UiColumn[] = [
  { key: 'chapter', label: 'Capítulo' },
  { key: 'readers', label: 'Leitores', width: '40%' },
  { key: 'finished', label: 'Terminaram', align: 'end' },
  { key: 'stopped', label: 'Pararam aqui', align: 'end' },
]
</script>

<template>
  <StateBlock
    :pending="pending && !insights"
    :error="error"
    @retry="refresh"
  >
    <div
      v-if="insights"
      class="performance"
    >
      <ul
        class="tiles"
        aria-label="Resumo"
      >
        <li
          v-for="t in tiles"
          :key="t.label"
          class="tile"
        >
          <span class="tile-label">
            <component
              :is="t.icon"
              :size="16"
              aria-hidden="true"
            />
            {{ t.label }}
          </span>
          <strong class="tile-value">{{ t.value }}</strong>
          <span class="tile-note">{{ t.note }}</span>
        </li>
      </ul>

      <section aria-labelledby="h-leitura">
        <h2 id="h-leitura">
          Leitura por capítulo
        </h2>
        <p class="lead">
          <template v-if="worst.length">
            Onde mais gente parou: <strong>{{ worst.map(c => `Cap. ${c.displayNumber} (${n(c.stopped)})`).join(', ') }}</strong>.
          </template>
          “Pararam aqui” conta quem não lê a obra há mais de 14 dias e ainda tinha o que ler.
        </p>
        <UiDataTable
          :columns="COLUMNS"
          :rows="insights.chapters"
          :row-key="c => c.id"
          :density-toggle="false"
          label="Leitura por capítulo"
          empty-title="Nenhum capítulo publicado"
          empty-description="Os números aparecem aqui depois da primeira publicação."
        >
          <template #cell-chapter="{ row }">
            <NuxtLink
              v-if="can('chapters.manage')"
              :to="`/obras/${workId}/capitulos/${row.id}`"
            >
              {{ chapterLabel(row) }}
            </NuxtLink>
            <template v-else>
              {{ chapterLabel(row) }}
            </template>
          </template>
          <template #cell-readers="{ row }">
            <span class="meter">
              <span
                class="track"
                aria-hidden="true"
              ><span
                v-if="row.readers"
                class="fill"
                :style="{ width: `${(row.readers / mostReaders) * 100}%` }"
              /></span>
              <span class="count">{{ n(row.readers) }}</span>
            </span>
          </template>
          <template #cell-finished="{ row }">
            {{ row.readers ? `${n(row.finished)} (${percent(row.finished, row.readers)}%)` : '—' }}
          </template>
          <template #cell-stopped="{ row }">
            {{ row.stopped ? n(row.stopped) : '—' }}
          </template>
        </UiDataTable>
      </section>

      <section aria-labelledby="h-notas">
        <h2 id="h-notas">
          Distribuição das notas
        </h2>
        <p
          v-if="!insights.ratingCount"
          class="lead"
        >
          Nenhum leitor avaliou a obra ainda.
        </p>
        <ul
          v-else
          class="scores"
        >
          <li
            v-for="s in scores"
            :key="s.score"
          >
            <span class="sr-only">Nota {{ s.score }}: {{ s.count === 1 ? '1 leitor' : `${n(s.count)} leitores` }}</span>
            <span
              class="score"
              aria-hidden="true"
            >{{ s.score }}</span>
            <span
              class="meter"
              aria-hidden="true"
            >
              <span class="track"><span
                v-if="s.count"
                class="fill"
                :style="{ width: `${(s.count / mostRatings) * 100}%` }"
              /></span>
              <span class="count">{{ n(s.count) }}</span>
            </span>
          </li>
        </ul>
      </section>
    </div>
  </StateBlock>
</template>

<style scoped>
.performance {
  display: grid;
  gap: var(--space-6);
}

.performance h2 {
  margin: 0 0 var(--space-2);
}

.tiles {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: var(--space-4);
  margin: 0;
  padding: 0;
  list-style: none;
}

.tile {
  display: grid;
  gap: var(--space-1);
  padding: var(--space-4);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface);
}

.tile-label {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  color: var(--muted);
  font-size: var(--text-sm);
  font-weight: var(--weight-medium);
}

.tile-value {
  font-family: var(--font-display);
  font-size: var(--text-3xl);
  line-height: var(--leading-tight);
}

.tile-note {
  color: var(--muted);
  font-size: var(--text-sm);
}

.lead {
  margin: 0 0 var(--space-4);
  max-width: 75ch;
  color: var(--muted);
}

.lead strong {
  color: var(--fg);
}

.meter {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}

.track {
  flex: 1;
  height: var(--space-2);
}

.fill {
  display: block;
  min-width: 2px;
  height: 100%;
  border-radius: 0 var(--radius-xs) var(--radius-xs) 0;
  background: var(--accent);
}

.count {
  min-width: 3ch;
  text-align: right;
  font-variant-numeric: tabular-nums;
}

.scores {
  display: grid;
  gap: var(--space-2);
  max-width: 32rem;
  margin: 0;
  padding: 0;
  list-style: none;
}

.scores li {
  display: grid;
  grid-template-columns: 2ch 1fr;
  gap: var(--space-3);
  align-items: center;
}

.score {
  color: var(--muted);
  text-align: right;
  font-variant-numeric: tabular-nums;
}

@media (width < 1200px) {
  .tiles {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

@media (width < 640px) {
  .tiles {
    gap: var(--space-3);
  }

  .tile {
    padding: var(--space-3);
  }
}
</style>
