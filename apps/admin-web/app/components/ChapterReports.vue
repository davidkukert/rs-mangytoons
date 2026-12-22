<script setup lang="ts">
import { Flag } from 'lucide-vue-next'
import { REPORT_QUEUE, SET_REPORT_STATUS } from '~/graphql/operations'
import type { Connection } from '~/graphql/types'
import { problems, type ReportedChapter, type ReportStatus } from '~/utils/reports'

/** Problems reported by readers, one card per chapter. */
const api = useApi()
const { can } = useSession()
const pending = usePendingCounts()

const TABS: { value: ReportStatus, label: string }[] = [
  { value: 'OPEN', label: 'Abertos' },
  { value: 'RESOLVED', label: 'Resolvidos' },
  { value: 'REJECTED', label: 'Recusados' },
]
const status = ref<ReportStatus>('OPEN')
const list = usePagedList<ReportedChapter>(async after =>
  (await api.request<{ reportQueue: Connection<ReportedChapter> }>(REPORT_QUEUE, { s: status.value, after })).reportQueue, [status])

const DONE: Record<ReportStatus, string> = {
  OPEN: 'De volta à fila.',
  RESOLVED: 'Resolvido. Quem relatou recebe um aviso.',
  REJECTED: 'Relatos recusados.',
}
const busy = ref<string | null>(null)
async function move(c: ReportedChapter, to: ReportStatus) {
  busy.value = `${c.chapterId}-${to}`
  await withFeedback(() => api.request(SET_REPORT_STATUS, { ids: c.reports.map(r => r.id), s: to }), DONE[to])
  busy.value = null
  // also after a failure: someone else may have changed them
  await Promise.all([list.refresh(), pending.refresh()])
}
</script>

<template>
  <div>
    <div class="toolbar">
      <div class="field">
        <label for="situacao">Situação</label>
        <select
          id="situacao"
          v-model="status"
          class="input"
        >
          <option
            v-for="t in TABS"
            :key="t.value"
            :value="t.value"
          >
            {{ t.label }}
          </option>
        </select>
      </div>
    </div>
    <StateBlock
      :pending="list.pending.value && !list.rows.value.length"
      :error="list.rows.value.length ? null : list.error.value"
      @retry="list.refresh"
    >
      <ul
        v-if="list.rows.value.length"
        class="chapters"
        aria-label="Capítulos com relatos"
      >
        <li
          v-for="c in list.rows.value"
          :key="c.chapterId"
          class="card"
        >
          <div class="head">
            <div>
              <h2>{{ c.workTitle }}</h2>
              <p class="muted">
                {{ chapterLabel(c) }} · {{ c.count === 1 ? '1 relato' : `${c.count} relatos` }} · último {{ relativeTime(c.lastReportedAt) }}
              </p>
            </div>
            <UiButton
              v-if="can('chapters.manage')"
              size="sm"
              :to="`/obras/${c.workId}/capitulos/${c.chapterId}`"
            >
              Abrir no editor<span class="sr-only">: {{ c.workTitle }}, {{ chapterLabel(c) }}</span>
            </UiButton>
          </div>
          <ul class="problems">
            <li
              v-for="p in problems(c.reports)"
              :key="p.key"
            >
              <span>{{ p.label }}</span>
              <span
                v-if="p.count > 1"
                class="badge"
              >{{ p.count }} leitores</span>
              <blockquote
                v-for="n in p.notes"
                :key="n.id"
              >
                {{ n.text }}
              </blockquote>
            </li>
          </ul>
          <p
            v-if="c.count > c.reports.length"
            class="hint"
          >
            Mostrando os {{ c.reports.length }} relatos mais recentes.
          </p>
          <div class="buttons">
            <template v-if="status === 'OPEN'">
              <UiButton
                variant="primary"
                size="sm"
                :loading="busy === `${c.chapterId}-RESOLVED`"
                :disabled="!!busy"
                @click="move(c, 'RESOLVED')"
              >
                Resolvido<span class="sr-only">: {{ c.workTitle }}, {{ chapterLabel(c) }}</span>
              </UiButton>
              <UiButton
                size="sm"
                :loading="busy === `${c.chapterId}-REJECTED`"
                :disabled="!!busy"
                @click="move(c, 'REJECTED')"
              >
                Recusar<span class="sr-only">: {{ c.workTitle }}, {{ chapterLabel(c) }}</span>
              </UiButton>
            </template>
            <UiButton
              v-else
              size="sm"
              :loading="busy === `${c.chapterId}-OPEN`"
              :disabled="!!busy"
              @click="move(c, 'OPEN')"
            >
              Reabrir<span class="sr-only">: {{ c.workTitle }}, {{ chapterLabel(c) }}</span>
            </UiButton>
          </div>
        </li>
      </ul>
      <UiEmptyState
        v-else
        :icon="Flag"
        :title="status === 'OPEN' ? 'Nenhum relato aberto' : 'Nada por aqui'"
        :description="status === 'OPEN' ? 'Quando um leitor relatar um problema em um capítulo, ele aparece aqui.' : 'Os relatos com esta situação aparecem aqui.'"
      />
      <UiButton
        v-if="list.hasMore.value"
        class="more"
        :loading="list.loadingMore.value"
        @click="list.loadMore"
      >
        Carregar mais
      </UiButton>
    </StateBlock>
  </div>
</template>

<style scoped>
.chapters {
  display: grid;
  gap: var(--space-4);
  max-width: 56rem;
  margin: 0;
  padding: 0;
  list-style: none;
}

.card {
  display: grid;
  gap: var(--space-3);
}

.head {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--space-3);
}

.head h2 {
  margin: 0;
  font-size: var(--text-lg);
}

.head p,
.card .hint {
  margin: 0;
  font-size: var(--text-sm);
}

.problems {
  display: grid;
  gap: var(--space-2);
  margin: 0;
  padding: 0;
  list-style: none;
}

.problems .badge {
  margin-left: var(--space-2);
}

blockquote {
  margin: var(--space-1) 0 0;
  padding-left: var(--space-3);
  border-left: 2px solid var(--border-strong);
  color: var(--muted);
  font-size: var(--text-sm);
  overflow-wrap: anywhere;
  white-space: pre-line;
}

.buttons {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}

.more {
  margin-top: var(--space-4);
}
</style>
