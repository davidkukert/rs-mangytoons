<script setup lang="ts">
import { ArrowLeft, BadgeCheck, BookOpenCheck, Download, Eye, UserPlus, UserRound } from 'lucide-vue-next'
import { SITE_STATS } from '~/graphql/operations'
import { downloadCsv } from '~/utils/csv'
import { longDay } from '~/utils/dashboard'
import { percent } from '~/utils/insights'
import { chaptersCsv, chartPoints, daysCsv, STATS_PERIODS, worksCsv, type SiteStats } from '~/utils/stats'

/** What is read, by day, by work and by chapter; or everything of one work. */
const api = useApi()
const route = useRoute()
const router = useRouter()
const { can } = useSession()

const workId = computed(() => (typeof route.query.obra === 'string' && route.query.obra) || null)
const days = computed({
  get: () => STATS_PERIODS.find(p => String(p) === route.query.dias) ?? 30,
  set: d => void router.replace({ query: { ...route.query, dias: d } }),
})
const { data, error, pending, refresh } = useAsync(
  async () => ({ of: workId.value, ...(await api.request<{ siteStats: SiteStats }>(SITE_STATS, { d: days.value, w: workId.value })).siteStats }),
  { watch: [days, workId] },
)
/** Never the numbers of another work while the new ones load. */
const stats = computed(() => (data.value?.of === workId.value ? data.value : null))
const workTitle = computed(() => (workId.value && stats.value?.chapters[0]?.workTitle) || '')
useHead({ title: () => `${workTitle.value || 'Estatísticas'} — Mangytoons Admin` })

const n = (v: number) => v.toLocaleString('pt-BR')
const rate = (r: { reads: number, finishes: number }) => (r.reads ? `${n(r.finishes)} (${Math.min(100, percent(r.finishes, r.reads))}%)` : '—')

const total = computed(() => (stats.value?.days ?? []).reduce((t, d) => ({
  reads: t.reads + d.reads,
  finishes: t.finishes + d.finishes,
  visitors: t.visitors + d.visitorReads,
  accounts: t.accounts + (d.newAccounts ?? 0),
  sold: t.sold + (d.subscriptions?.sold ?? 0),
  ended: t.ended + (d.subscriptions?.ended ?? 0),
  refunded: t.refunded + (d.subscriptions?.refunded ?? 0),
}), { reads: 0, finishes: 0, visitors: 0, accounts: 0, sold: 0, ended: 0, refunded: 0 }))
const { parts, refresh: refreshParts } = useSiteParts()
onMounted(() => void refreshParts().catch(() => undefined))
const sales = computed(() => !!stats.value?.days[0]?.subscriptions && !!parts.value?.sales)
const accounts = computed(() => typeof stats.value?.days[0]?.newAccounts === 'number')

const tiles = computed(() => {
  const t = total.value
  const list = [
    { label: 'Leituras', icon: Eye, value: n(t.reads), note: 'um capítulo por pessoa em cada dia' },
    { label: 'Terminadas', icon: BookOpenCheck, value: `${Math.min(100, percent(t.finishes, t.reads))}%`, note: `${n(t.finishes)} até a última página` },
    { label: 'Sem conta', icon: UserRound, value: `${percent(t.visitors, t.reads)}%`, note: `${n(t.visitors)} leituras de visitantes` },
  ]
  if (accounts.value) list.push({ label: 'Contas novas', icon: UserPlus, value: n(t.accounts), note: 'cadastros no período' })
  if (sales.value) list.push({ label: 'Assinaturas', icon: BadgeCheck, value: n(t.sold), note: `pagas ou renovadas · ${n(t.ended)} encerradas · ${n(t.refunded)} devolvidas` })
  return list
})
const byWeek = computed(() => (stats.value?.days.length ?? 0) > 90)

const FEW = 10
const allWorks = ref(false)
const allChapters = ref(false)
watch([days, workId], () => {
  allWorks.value = allChapters.value = false
})
const works = computed(() => (stats.value?.works ?? []).slice(0, allWorks.value ? undefined : FEW))
const chapters = computed(() => (stats.value?.chapters ?? []).slice(0, allChapters.value || workId.value ? undefined : FEW))

const WORK_COLUMNS: UiColumn[] = [
  { key: 'title', label: 'Obra' },
  { key: 'reads', label: 'Leituras', align: 'end' },
  { key: 'finishes', label: 'Terminadas', align: 'end' },
]
const CHAPTER_COLUMNS = computed<UiColumn[]>(() => [
  { key: 'chapter', label: 'Capítulo' },
  ...(workId.value ? [] : [{ key: 'workTitle', label: 'Obra' }]),
  { key: 'reads', label: 'Leituras', align: 'end' },
  { key: 'finishes', label: 'Terminadas', align: 'end' },
  ...(workId.value ? [{ key: 'stopped', label: 'Pararam aqui', align: 'end' as const }] : []),
])
/** the same period, for one work */
const ofWork = (id: string) => ({ query: { ...route.query, obra: id } })
const file = (what: string) => `${what}-${days.value}-dias`
</script>

<template>
  <div class="stats">
    <div>
      <NuxtLink
        v-if="workId"
        class="back"
        :to="{ query: { ...route.query, obra: undefined } }"
      >
        <ArrowLeft
          :size="16"
          aria-hidden="true"
        />
        Todas as obras
      </NuxtLink>
      <div class="head">
        <h1>{{ workTitle ? `Estatísticas: ${workTitle}` : 'Estatísticas' }}</h1>
        <PeriodPicker
          v-model="days"
          :periods="STATS_PERIODS"
        />
      </div>
      <p class="lead">
        São somas por dia, no horário de Brasília. Nada aqui diz quem leu.
      </p>
    </div>

    <StateBlock
      :pending="pending && !stats"
      :error="error && !stats ? error : null"
      @retry="refresh"
    >
      <template v-if="stats">
        <StatTiles
          :tiles="tiles"
          :class="{ stale: pending }"
        />

        <section
          class="card"
          aria-labelledby="h-dias"
        >
          <div class="section-head">
            <h2 id="h-dias">
              {{ byWeek ? 'Leituras por semana' : 'Leituras por dia' }}
            </h2>
            <UiButton
              :icon="Download"
              size="sm"
              @click="downloadCsv(file('leituras'), daysCsv(stats.days))"
            >
              Baixar CSV<span class="sr-only"> por dia</span>
            </UiButton>
          </div>
          <ActivityChart
            :points="chartPoints(stats.days)"
            unit="leituras"
            :by-week="byWeek"
            :stale="pending"
          >
            <details>
              <summary>Ver tabela</summary>
              <div
                class="table-wrap days"
                tabindex="0"
                role="region"
                aria-label="Leituras por dia"
              >
                <table class="table">
                  <thead>
                    <tr>
                      <th scope="col">
                        Dia
                      </th>
                      <th scope="col">
                        Leituras
                      </th>
                      <th scope="col">
                        Terminadas
                      </th>
                      <th scope="col">
                        Sem conta
                      </th>
                      <th
                        v-if="accounts"
                        scope="col"
                      >
                        Contas novas
                      </th>
                      <template v-if="sales">
                        <th scope="col">
                          Assinaturas pagas
                        </th>
                        <th scope="col">
                          Encerradas
                        </th>
                        <th scope="col">
                          Devolvidas
                        </th>
                      </template>
                    </tr>
                  </thead>
                  <tbody>
                    <tr
                      v-for="d in [...stats.days].reverse()"
                      :key="d.day"
                    >
                      <th scope="row">
                        {{ longDay(d.day) }}
                      </th>
                      <td>{{ n(d.reads) }}</td>
                      <td>{{ n(d.finishes) }}</td>
                      <td>{{ n(d.visitorReads) }}</td>
                      <td v-if="accounts">
                        {{ n(d.newAccounts ?? 0) }}
                      </td>
                      <template v-if="d.subscriptions">
                        <td>{{ n(d.subscriptions.sold) }}</td>
                        <td>{{ n(d.subscriptions.ended) }}</td>
                        <td>{{ n(d.subscriptions.refunded) }}</td>
                      </template>
                    </tr>
                  </tbody>
                </table>
              </div>
            </details>
          </ActivityChart>
        </section>

        <section
          v-if="!workId"
          aria-labelledby="h-obras"
        >
          <div class="section-head">
            <h2 id="h-obras">
              Obras mais lidas
            </h2>
            <UiButton
              :icon="Download"
              size="sm"
              :disabled="!stats.works.length"
              @click="downloadCsv(file('obras'), worksCsv(stats.works))"
            >
              Baixar CSV<span class="sr-only"> das obras</span>
            </UiButton>
          </div>
          <UiDataTable
            :columns="WORK_COLUMNS"
            :rows="works"
            :row-key="w => w.id"
            :density-toggle="false"
            label="Obras mais lidas"
            empty-title="Nenhuma leitura no período"
            empty-description="As obras aparecem aqui assim que alguém abrir um capítulo."
          >
            <template #cell-title="{ row }">
              <NuxtLink :to="ofWork(row.id)">
                {{ row.title }}
              </NuxtLink>
            </template>
            <template #cell-reads="{ row }">
              {{ n(row.reads) }}
            </template>
            <template #cell-finishes="{ row }">
              {{ rate(row) }}
            </template>
          </UiDataTable>
          <UiButton
            v-if="stats.works.length > FEW"
            class="more"
            @click="allWorks = !allWorks"
          >
            {{ allWorks ? 'Mostrar menos obras' : `Mostrar ${stats.works.length} obras` }}
          </UiButton>
        </section>

        <section aria-labelledby="h-capitulos">
          <div class="section-head">
            <h2 id="h-capitulos">
              {{ workId ? 'Capítulos' : 'Capítulos mais lidos' }}
            </h2>
            <UiButton
              :icon="Download"
              size="sm"
              :disabled="!stats.chapters.length"
              @click="downloadCsv(file('capitulos'), chaptersCsv(stats.chapters))"
            >
              Baixar CSV<span class="sr-only"> dos capítulos</span>
            </UiButton>
          </div>
          <p
            v-if="workId"
            class="lead"
          >
            “Pararam aqui” não depende do período: conta quem tem conta, não lê a obra há mais de 14 dias e ainda tinha o que ler.
          </p>
          <UiDataTable
            :columns="CHAPTER_COLUMNS"
            :rows="chapters"
            :row-key="c => c.id"
            :density-toggle="false"
            label="Capítulos"
            :empty-title="workId ? 'Nenhum capítulo publicado' : 'Nenhuma leitura no período'"
            empty-description="Os capítulos aparecem aqui assim que alguém abrir um."
          >
            <template #cell-chapter="{ row }">
              <NuxtLink
                v-if="can('chapters.manage')"
                :to="`/obras/${row.workId}/capitulos/${row.id}`"
              >
                {{ chapterLabel(row) }}
              </NuxtLink>
              <template v-else>
                {{ chapterLabel(row) }}
              </template>
            </template>
            <template #cell-workTitle="{ row }">
              <NuxtLink :to="ofWork(row.workId)">
                {{ row.workTitle }}
              </NuxtLink>
            </template>
            <template #cell-reads="{ row }">
              {{ n(row.reads) }}
            </template>
            <template #cell-finishes="{ row }">
              {{ rate(row) }}
            </template>
            <template #cell-stopped="{ row }">
              {{ row.stopped ? n(row.stopped) : '—' }}
            </template>
          </UiDataTable>
          <UiButton
            v-if="!workId && stats.chapters.length > FEW"
            class="more"
            @click="allChapters = !allChapters"
          >
            {{ allChapters ? 'Mostrar menos capítulos' : `Mostrar ${stats.chapters.length} capítulos` }}
          </UiButton>
        </section>
      </template>
    </StateBlock>
  </div>
</template>

<style scoped>
.stats {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-6);
}

.head,
.section-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
}

.head h1,
.section-head h2 {
  margin: 0;
  overflow-wrap: anywhere;
}

.section-head {
  margin-bottom: var(--space-3);
}

.back {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  margin-bottom: var(--space-2);
}

.lead {
  margin: var(--space-2) 0 0;
  max-width: 75ch;
  color: var(--muted);
}

section .lead {
  margin: 0 0 var(--space-3);
}

.stale {
  opacity: 0.6;
}

.days {
  max-height: 24rem;
  overflow: auto;
}

.more {
  margin-top: var(--space-3);
}
</style>
