<script setup lang="ts">
import { DASHBOARD } from '~/graphql/operations'

useHead({ title: 'Painel — Mangytoons Admin' })
const api = useApi()

type TotalKey = 'worksPublished' | 'worksDraft' | 'worksArchived' | 'worksDeleted' | 'chaptersPublished' | 'chaptersDraft'
  | 'chaptersDeleted' | 'pages' | 'mediaBytes' | 'mediaPendingGc' | 'usersTotal' | 'usersActive' | 'usersSuspended'
  | 'usersNewLast7Days' | 'readersActiveLast7Days' | 'sessionsActive'
type Totals = Record<TotalKey, number>
interface Dash {
  adminDashboard: {
    totals: Totals
    activity: { day: string, newUsers: number, chaptersPublished: number, activeReaders: number }[]
    topWorks: { id: string, title: string, slug: string, viewCount: number, favorites: number, lastChapterAt: string | null }[]
  }
}
const days = ref(14)
const { data, error, pending, refresh } = useAsync(() => api.request<Dash>(DASHBOARD, { days: days.value }), { watch: [days] })
const t = computed(() => data.value?.adminDashboard.totals)
const activity = computed(() => data.value?.adminDashboard.activity ?? [])
const max = computed(() => Math.max(1, ...activity.value.map(a => a.activeReaders)))

const cards = computed(() => t.value
  ? [
      { label: 'Obras publicadas', value: t.value.worksPublished, note: `${t.value.worksDraft} rascunhos · ${t.value.worksArchived} arquivadas` },
      { label: 'Capítulos publicados', value: t.value.chaptersPublished, note: `${t.value.chaptersDraft} rascunhos` },
      { label: 'Páginas', value: t.value.pages, note: formatBytes(t.value.mediaBytes) },
      { label: 'Leitores ativos (7 d)', value: t.value.readersActiveLast7Days, note: `${t.value.sessionsActive} sessões ativas` },
      { label: 'Usuários', value: t.value.usersTotal, note: `${t.value.usersNewLast7Days} novos em 7 d · ${t.value.usersSuspended} suspensos/banidos` },
      { label: 'Lixeira', value: t.value.worksDeleted + t.value.chaptersDeleted, note: `${t.value.worksDeleted} obras · ${t.value.chaptersDeleted} capítulos · ${t.value.mediaPendingGc} mídias a limpar` },
    ]
  : [])
</script>

<template>
  <div>
    <div class="row spread">
      <h1>Painel</h1>
      <label class="row">
        Período
        <select
          v-model.number="days"
          class="input period"
        >
          <option :value="7">7 dias</option>
          <option :value="14">14 dias</option>
          <option :value="30">30 dias</option>
          <option :value="90">90 dias</option>
        </select>
      </label>
    </div>
    <StateBlock
      :pending="pending && !data"
      :error="error"
      @retry="refresh"
    >
      <ul class="cards">
        <li
          v-for="c in cards"
          :key="c.label"
          class="card"
        >
          <span class="muted">{{ c.label }}</span>
          <strong class="value">{{ c.value.toLocaleString('pt-BR') }}</strong>
          <span class="hint">{{ c.note }}</span>
        </li>
      </ul>

      <section class="card section">
        <h2>Leitores ativos por dia</h2>
        <div
          class="bars"
          role="img"
          :aria-label="`Leitores ativos por dia nos últimos ${days} dias`"
        >
          <div
            v-for="a in activity"
            :key="a.day"
            class="bar"
            :title="`${a.day}: ${a.activeReaders} leitores, ${a.newUsers} cadastros, ${a.chaptersPublished} capítulos`"
          >
            <span :style="{ height: `${(a.activeReaders / max) * 100}%` }" />
          </div>
        </div>
        <details>
          <summary>Ver tabela</summary>
          <div class="table-wrap">
            <table class="table">
              <thead><tr><th>Dia</th><th>Leitores</th><th>Cadastros</th><th>Capítulos publicados</th></tr></thead>
              <tbody>
                <tr
                  v-for="a in activity"
                  :key="a.day"
                >
                  <td>{{ a.day }}</td><td>{{ a.activeReaders }}</td><td>{{ a.newUsers }}</td><td>{{ a.chaptersPublished }}</td>
                </tr>
              </tbody>
            </table>
          </div>
        </details>
      </section>

      <section class="section">
        <h2>Obras mais lidas</h2>
        <div class="table-wrap">
          <table class="table">
            <thead><tr><th>Obra</th><th>Leituras</th><th>Favoritos</th><th>Último capítulo</th></tr></thead>
            <tbody>
              <tr
                v-for="w in data?.adminDashboard.topWorks"
                :key="w.id"
              >
                <td><NuxtLink :to="`/obras/${w.id}`">{{ w.title }}</NuxtLink></td>
                <td>{{ w.viewCount.toLocaleString('pt-BR') }}</td>
                <td>{{ w.favorites }}</td>
                <td>{{ relativeTime(w.lastChapterAt) || '—' }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </section>
    </StateBlock>
  </div>
</template>

<style scoped>
.period {
  width: auto;
}

.cards {
  list-style: none;
  padding: 0;
  margin: 0 0 1.25rem;
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
  gap: 0.75rem;
}

.cards li {
  display: grid;
  gap: 0.15rem;
}

.value {
  font-size: 1.8rem;
}

.section {
  margin-bottom: 1.25rem;
}

.bars {
  display: flex;
  align-items: flex-end;
  gap: 3px;
  height: 140px;
  margin-bottom: 0.75rem;
}

.bar {
  flex: 1;
  height: 100%;
  display: flex;
  align-items: flex-end;
  background: var(--surface-2);
  border-radius: var(--radius-xs);
}

.bar span {
  display: block;
  width: 100%;
  min-height: 2px;
  background: var(--accent);
  border-radius: var(--radius-xs);
}
</style>
