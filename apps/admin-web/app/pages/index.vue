<script setup lang="ts">
import type { Component } from 'vue'
import { ArrowDownRight, ArrowRight, ArrowUpRight, BookOpen, FileText, Minus, Trash2, UserPlus, Users, UsersRound } from 'lucide-vue-next'
import { DASHBOARD } from '~/graphql/operations'
import { delta, longDay, mean, splitPeriods, sum, type DayActivity, type Delta } from '~/utils/dashboard'

useHead({ title: 'Painel — Mangytoons Admin' })
const api = useApi()

type TotalKey = 'worksPublished' | 'worksDraft' | 'worksArchived' | 'worksDeleted' | 'chaptersPublished' | 'chaptersDraft'
  | 'chaptersDeleted' | 'pages' | 'mediaBytes' | 'mediaPendingGc' | 'usersTotal' | 'usersActive' | 'usersSuspended'
  | 'usersNewLast7Days' | 'readersActiveLast7Days' | 'sessionsActive'
interface TopWork { id: string, title: string, slug: string, viewCount: number, favorites: number, lastChapterAt: string | null, cover: { url: string, width: number, height: number } | null }
interface Upcoming { id: string, workId: string, workTitle: string, displayNumber: string, title: string, scheduledAt: string }
interface Dash {
  adminDashboard: { totals: Record<TotalKey, number>, activity: DayActivity[], topWorks: TopWork[], upcomingChapters?: Upcoming[] }
}

const PERIODS = [7, 14, 30, 90]
const days = ref(14)
// twice the period: the second half is compared with the first
const { data, error, pending, refresh } = useAsync(() => api.request<Dash>(DASHBOARD, { days: days.value * 2 }), { watch: [days] })
const t = computed(() => data.value?.adminDashboard.totals)
const periods = computed(() => splitPeriods(data.value?.adminDashboard.activity ?? [], days.value))
const current = computed(() => periods.value.current)
const previous = computed(() => periods.value.previous)

interface Kpi { label: string, value: string, icon: Component, note: string, to: string, linkLabel: string, delta?: Delta }
const fmt = (n: number) => Math.round(n).toLocaleString('pt-BR')
const kpis = computed<Kpi[]>(() => {
  const x = t.value
  if (!x) return []
  const readers = mean(current.value, a => a.activeReaders)
  const newUsers = sum(current.value, a => a.newUsers)
  const chapters = sum(current.value, a => a.chaptersPublished)
  return [
    {
      label: 'Leitores por dia', value: readers < 10 && readers % 1 ? readers.toLocaleString('pt-BR', { maximumFractionDigits: 1 }) : fmt(readers), icon: UsersRound,
      note: `média · ${fmt(x.readersActiveLast7Days)} leitores nos últimos 7 dias`, to: '/usuarios', linkLabel: 'Ver usuários',
      delta: delta(readers, mean(previous.value, a => a.activeReaders)),
    },
    {
      label: 'Novos usuários', value: fmt(newUsers), icon: UserPlus,
      note: `${fmt(x.usersTotal)} contas · ${fmt(x.sessionsActive)} sessões ativas`, to: '/usuarios', linkLabel: 'Ver usuários',
      delta: delta(newUsers, sum(previous.value, a => a.newUsers)),
    },
    {
      label: 'Capítulos publicados', value: fmt(chapters), icon: FileText,
      note: `${fmt(x.chaptersPublished)} no total · ${fmt(x.chaptersDraft)} rascunhos`, to: '/obras', linkLabel: 'Ver obras',
      delta: delta(chapters, sum(previous.value, a => a.chaptersPublished)),
    },
    {
      label: 'Obras publicadas', value: fmt(x.worksPublished), icon: BookOpen,
      note: `${fmt(x.worksDraft)} rascunhos · ${fmt(x.worksArchived)} arquivadas`, to: '/obras', linkLabel: 'Ver obras',
    },
    {
      label: 'Contas', value: fmt(x.usersTotal), icon: Users,
      note: `${fmt(x.usersActive)} ativas · ${fmt(x.usersSuspended)} suspensas ou banidas`, to: '/usuarios', linkLabel: 'Ver usuários',
    },
    {
      label: 'Na lixeira', value: fmt(x.worksDeleted + x.chaptersDeleted), icon: Trash2,
      note: `${fmt(x.worksDeleted)} obras · ${fmt(x.chaptersDeleted)} capítulos · ${fmt(x.pages)} páginas (${formatBytes(x.mediaBytes)}) no acervo`, to: '/obras?aba=lixeira', linkLabel: 'Abrir a lixeira',
    },
  ]
})
const DELTA_ICON = { up: ArrowUpRight, down: ArrowDownRight, flat: Minus }

const chartPoints = computed(() => current.value.map(a => ({ day: a.day, value: a.activeReaders })))

const upcoming = computed(() => data.value?.adminDashboard.upcomingChapters ?? [])
const UPCOMING_COLUMNS: UiColumn[] = [
  { key: 'scheduledAt', label: 'Quando' },
  { key: 'chapter', label: 'Capítulo' },
  { key: 'workTitle', label: 'Obra' },
]

const TOP_COLUMNS: UiColumn[] = [
  { key: 'cover', label: 'Capa', hideLabel: true, width: '3.5rem' },
  { key: 'title', label: 'Obra' },
  { key: 'viewCount', label: 'Leituras', align: 'end' },
  { key: 'favorites', label: 'Favoritos', align: 'end' },
  { key: 'lastChapterAt', label: 'Último capítulo' },
]
</script>

<template>
  <div class="dashboard">
    <div class="head">
      <h1>Painel</h1>
      <div
        class="periods"
        role="radiogroup"
        aria-label="Período"
      >
        <button
          v-for="p in PERIODS"
          :key="p"
          type="button"
          role="radio"
          class="period"
          :aria-checked="days === p"
          :tabindex="days === p ? 0 : -1"
          @click="days = p"
          @keydown.right.prevent="days = PERIODS[(PERIODS.indexOf(days) + 1) % PERIODS.length]!"
          @keydown.left.prevent="days = PERIODS[(PERIODS.indexOf(days) + PERIODS.length - 1) % PERIODS.length]!"
        >
          {{ p }} dias
        </button>
      </div>
    </div>

    <StateBlock
      :pending="pending && !data"
      :error="error && !data ? error : null"
      @retry="refresh"
    >
      <ul
        class="kpis"
        :class="{ stale: pending }"
      >
        <li
          v-for="k in kpis"
          :key="k.label"
          class="kpi"
        >
          <div class="kpi-top">
            <span class="kpi-icon">
              <component
                :is="k.icon"
                :size="18"
                aria-hidden="true"
              />
            </span>
            <span class="kpi-label">{{ k.label }}</span>
          </div>
          <strong class="kpi-value">{{ k.value }}</strong>
          <p
            v-if="k.delta"
            class="kpi-delta"
            :class="k.delta.direction"
          >
            <component
              :is="DELTA_ICON[k.delta.direction]"
              :size="14"
              aria-hidden="true"
            />
            {{ k.delta.text }} <span class="muted">vs. {{ days }} dias anteriores</span>
          </p>
          <p class="kpi-note">
            {{ k.note }}
          </p>
          <NuxtLink
            :to="k.to"
            class="kpi-link"
            :aria-label="`${k.linkLabel} (${k.label})`"
          >
            {{ k.linkLabel }}
            <ArrowRight
              :size="14"
              aria-hidden="true"
            />
          </NuxtLink>
        </li>
      </ul>

      <section
        class="card"
        aria-labelledby="h-leitores"
      >
        <h2 id="h-leitores">
          Leitores ativos por dia
        </h2>
        <ActivityChart
          :points="chartPoints"
          unit="leitores"
          :stale="pending"
        >
          <details>
            <summary>Ver tabela</summary>
            <div class="table-wrap">
              <table class="table">
                <caption class="sr-only">
                  Atividade por dia nos últimos {{ days }} dias
                </caption>
                <thead>
                  <tr>
                    <th scope="col">
                      Dia
                    </th>
                    <th scope="col">
                      Leitores
                    </th>
                    <th scope="col">
                      Cadastros
                    </th>
                    <th scope="col">
                      Capítulos publicados
                    </th>
                  </tr>
                </thead>
                <tbody>
                  <tr
                    v-for="a in current"
                    :key="a.day"
                  >
                    <th scope="row">
                      {{ longDay(a.day) }}
                    </th>
                    <td>{{ a.activeReaders }}</td>
                    <td>{{ a.newUsers }}</td>
                    <td>{{ a.chaptersPublished }}</td>
                  </tr>
                </tbody>
              </table>
            </div>
          </details>
        </ActivityChart>
      </section>

      <section
        v-if="upcoming.length"
        aria-labelledby="h-agenda"
      >
        <h2 id="h-agenda">
          Próximas publicações
        </h2>
        <UiDataTable
          :columns="UPCOMING_COLUMNS"
          :rows="upcoming"
          :row-key="c => c.id"
          :density-toggle="false"
          label="Próximas publicações"
        >
          <template #cell-scheduledAt="{ row }">
            {{ formatDateTime(row.scheduledAt) }}
          </template>
          <template #cell-chapter="{ row }">
            <NuxtLink :to="`/obras/${row.workId}/capitulos/${row.id}`">
              {{ chapterLabel(row) }}
            </NuxtLink>
          </template>
          <template #cell-workTitle="{ row }">
            <NuxtLink :to="`/obras/${row.workId}`">
              {{ row.workTitle }}
            </NuxtLink>
          </template>
        </UiDataTable>
      </section>

      <section aria-labelledby="h-top">
        <h2 id="h-top">
          Obras mais lidas
        </h2>
        <UiDataTable
          :columns="TOP_COLUMNS"
          :rows="data?.adminDashboard.topWorks ?? []"
          :row-key="w => w.id"
          :density-toggle="false"
          label="Obras mais lidas"
          empty-title="Nenhuma obra ainda"
          empty-description="As obras mais lidas aparecem aqui quando houver leituras."
        >
          <template #cell-cover="{ row }">
            <img
              v-if="row.cover"
              class="thumb"
              :src="smallestUrl(row.cover)"
              alt=""
            >
            <span
              v-else
              class="thumb"
            />
          </template>
          <template #cell-title="{ row }">
            <NuxtLink :to="`/obras/${row.id}`">
              {{ row.title }}
            </NuxtLink>
          </template>
          <template #cell-viewCount="{ row }">
            {{ row.viewCount.toLocaleString('pt-BR') }}
          </template>
          <template #cell-lastChapterAt="{ row }">
            {{ relativeTime(row.lastChapterAt) || '—' }}
          </template>
        </UiDataTable>
      </section>
    </StateBlock>
  </div>
</template>

<style scoped>
.dashboard {
  display: grid;
  gap: var(--space-6);
}

.head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
}

.head h1 {
  margin: 0;
}

.periods {
  display: inline-flex;
  gap: var(--space-0-5);
  padding: var(--space-0-5);
  border-radius: var(--radius-md);
  background: var(--surface-2);
}

.period {
  padding: var(--space-1) var(--space-3);
  border: 0;
  border-radius: var(--radius-sm);
  background: none;
  color: var(--muted);
  font: inherit;
  font-size: var(--text-sm);
  font-weight: var(--weight-medium);
  cursor: pointer;
}

.period[aria-checked='true'] {
  background: var(--surface);
  color: var(--fg);
  box-shadow: var(--shadow-sm);
}

/* 3 × 2 on wide screens, 2 × 3, then one column: never an orphan card */
.kpis {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: var(--space-4);
  margin: 0;
  padding: 0;
  list-style: none;
  transition: opacity var(--duration-fast) var(--ease-out);
}

.kpis.stale {
  opacity: 0.6;
}

.kpi {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  padding: var(--space-4);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface);
}

.kpi-top {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.kpi-icon {
  display: grid;
  place-items: center;
  width: var(--control-h-sm);
  height: var(--control-h-sm);
  border-radius: var(--radius-md);
  background: var(--accent-soft);
  color: var(--accent-soft-fg);
}

.kpi-label {
  color: var(--muted);
  font-size: var(--text-sm);
  font-weight: var(--weight-medium);
}

.kpi-value {
  font-family: var(--font-display);
  font-size: var(--text-3xl);
  line-height: var(--leading-tight);
  font-variant-numeric: tabular-nums;
}

.kpi-delta {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  margin: 0;
  font-size: var(--text-sm);
  font-weight: var(--weight-semibold);
}

.kpi-delta.up {
  color: var(--ok);
}

.kpi-delta.down {
  color: var(--danger);
}

.kpi-delta .muted {
  font-weight: var(--weight-regular);
}

.kpi-note {
  margin: 0;
  color: var(--muted);
  font-size: var(--text-sm);
}

.kpi-link {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  margin-top: auto;
  padding-top: var(--space-2);
  font-size: var(--text-sm);
  font-weight: var(--weight-semibold);
  text-decoration: none;
}

.kpi-link:hover {
  text-decoration: underline;
}

.dashboard h2 {
  margin: 0 0 var(--space-4);
}

details {
  margin-top: var(--space-2);
}

summary {
  color: var(--muted);
  font-size: var(--text-sm);
  cursor: pointer;
}

details .table th[scope='row'] {
  background: none;
  color: inherit;
  font-size: inherit;
  font-weight: var(--weight-regular);
  letter-spacing: normal;
  text-transform: none;
}

@media (width < 1200px) {
  .kpis {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

@media (width < 640px) {
  .kpis {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
