<script setup lang="ts">
import { BookOpenCheck, Eye } from 'lucide-vue-next'
import { GROUP_STATS } from '~/graphql/operations'
import { percent } from '~/utils/insights'
import { chartPoints, STATS_PERIODS } from '~/utils/stats'

/** What was read of the chapters of a group. Only sums: never who read. */
const props = defineProps<{ groupId: string }>()
interface Day { day: string, reads: number, finishes: number }
interface Chapter { chapterId: string, workTitle: string, displayNumber: string, title: string, reads: number, finishes: number }
const days = ref(30)
const { data, error, pending, refresh } = useAsync(async () =>
  (await useApi().request<{ group: { stats: { days: Day[], chapters: Chapter[] } } }>(GROUP_STATS, { id: props.groupId, d: days.value })).group.stats, { watch: [days] })
const n = (v: number) => v.toLocaleString('pt-BR')
const tiles = computed(() => {
  const list = data.value?.days ?? []
  const reads = list.reduce((t, d) => t + d.reads, 0)
  const finishes = list.reduce((t, d) => t + d.finishes, 0)
  return [
    { label: 'Leituras', icon: Eye, value: n(reads), note: 'um capítulo por pessoa em cada dia' },
    { label: 'Terminadas', icon: BookOpenCheck, value: `${Math.min(100, percent(finishes, reads))}%`, note: `${n(finishes)} até a última página` },
  ]
})
const byWeek = computed(() => (data.value?.days.length ?? 0) > 90)
const COLUMNS: UiColumn[] = [
  { key: 'chapter', label: 'Capítulo' },
  { key: 'reads', label: 'Leituras', align: 'end' },
  { key: 'finishes', label: 'Terminadas', align: 'end' },
]
</script>

<template>
  <section aria-labelledby="h-leituras">
    <div class="row spread">
      <h2 id="h-leituras">
        Leituras
      </h2>
      <PeriodPicker
        v-model="days"
        :periods="STATS_PERIODS"
      />
    </div>
    <p class="muted">
      Só dos capítulos creditados ao grupo, em somas por dia. Nada aqui diz quem leu.
    </p>
    <StateBlock
      :pending="pending && !data"
      :error="error && !data ? error : null"
      @retry="refresh"
    >
      <template v-if="data">
        <StatTiles :tiles="tiles" />
        <ActivityChart
          :points="chartPoints(data.days)"
          unit="leituras"
          :by-week="byWeek"
          :stale="pending"
        />
        <UiDataTable
          :columns="COLUMNS"
          :rows="data.chapters"
          :row-key="c => c.chapterId"
          :density-toggle="false"
          label="Capítulos mais lidos"
          empty-title="Nada lido no período."
          empty-description="As leituras aparecem aqui no mesmo dia."
        >
          <template #cell-chapter="{ row }">
            {{ row.workTitle }} · {{ chapterLabel(row) }}
          </template>
          <template #cell-reads="{ row }">
            {{ n(row.reads) }}
          </template>
          <template #cell-finishes="{ row }">
            {{ n(row.finishes) }}
          </template>
        </UiDataTable>
      </template>
    </StateBlock>
  </section>
</template>

<style scoped>
section {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-4);
}

h2,
p {
  margin: 0;
}
</style>
