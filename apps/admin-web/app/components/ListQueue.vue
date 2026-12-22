<script setup lang="ts">
import { ListOrdered } from 'lucide-vue-next'
import { LIST_QUEUE, MODERATE_LIST } from '~/graphql/operations'
import type { Connection } from '~/graphql/types'
import type { ModeratedList } from '~/utils/comments'

/** Readers' lists waiting for approval or reported, and the ones hidden. */
const api = useApi()
const pending = usePendingCounts()

const status = ref<'PENDING' | 'HIDDEN'>('PENDING')
const list = usePagedList<ModeratedList>(async after =>
  (await api.request<{ listQueue: Connection<ModeratedList> }>(LIST_QUEUE, { s: status.value, after })).listQueue, [status])
const refresh = () => Promise.all([list.refresh(), pending.refresh()])

const busy = ref<string | null>(null)
async function decide(l: ModeratedList, decision: 'APPROVE' | 'REFUSE' | 'HIDE' | 'RESTORE') {
  const done = { APPROVE: l.awaitsApproval ? 'Lista publicada.' : 'Lista mantida.', REFUSE: 'Lista recusada: voltou a ser privada.', HIDE: 'Lista oculta.', RESTORE: 'Lista restaurada.' }
  busy.value = l.id
  await withFeedback(() => api.request(MODERATE_LIST, { id: l.id, v: l.version, d: decision }), done[decision])
  busy.value = null
  // also after a failure: the owner may have edited it
  await refresh()
}
const suspending = ref<ModeratedList['author'] | null>(null)
const metaOf = (l: ModeratedList) => `${l.hidden ? 'Oculta' : l.awaitsApproval ? 'Esperando aprovação' : 'Publicada'} · alterada ${relativeTime(l.updatedAt)}`
</script>

<template>
  <div>
    <div class="toolbar">
      <div class="field">
        <label for="fila-listas">Mostrar</label>
        <select
          id="fila-listas"
          v-model="status"
          class="input"
        >
          <option value="PENDING">
            Para avaliar
          </option>
          <option value="HIDDEN">
            Ocultas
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
        class="lists"
        aria-label="Listas para moderar"
      >
        <ModerationCard
          v-for="l in list.rows.value"
          :key="l.id"
          :author="l.author"
          :meta="metaOf(l)"
          :label="`Lista ${l.title}`"
          :words="l.words"
          :reports="l.reports"
          @suspend="suspending = $event"
        >
          <div>
            <h2>
              <MarkedText
                :text="l.title"
                :words="l.words"
              />
            </h2>
            <p v-if="l.description">
              <MarkedText
                :text="l.description"
                :words="l.words"
              />
            </p>
          </div>
          <template #actions>
            <template v-if="!l.hidden">
              <UiButton
                variant="primary"
                size="sm"
                :disabled="!!busy"
                @click="decide(l, 'APPROVE')"
              >
                {{ l.awaitsApproval ? 'Aprovar' : 'Manter' }}
              </UiButton>
              <UiButton
                v-if="l.awaitsApproval"
                size="sm"
                :disabled="!!busy"
                @click="decide(l, 'REFUSE')"
              >
                Recusar
              </UiButton>
              <UiButton
                v-else
                size="sm"
                :disabled="!!busy"
                @click="decide(l, 'HIDE')"
              >
                Ocultar
              </UiButton>
            </template>
            <UiButton
              v-else
              variant="primary"
              size="sm"
              :disabled="!!busy"
              @click="decide(l, 'RESTORE')"
            >
              Restaurar
            </UiButton>
          </template>
        </ModerationCard>
      </ul>
      <UiEmptyState
        v-else
        :icon="ListOrdered"
        :title="status === 'PENDING' ? 'Nada para avaliar' : 'Nenhuma lista oculta'"
        :description="status === 'PENDING' ? 'Listas com palavras proibidas esperam aqui antes de serem publicadas, junto com as denunciadas.' : 'As listas que você ocultar aparecem aqui e podem ser restauradas.'"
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
    <SuspendDialog
      v-model:author="suspending"
      @done="refresh"
    />
  </div>
</template>

<style scoped>
.lists {
  display: grid;
  gap: var(--space-4);
  max-width: 56rem;
  margin: 0;
  padding: 0;
  list-style: none;
}

.lists h2,
.lists p {
  margin: 0;
}

.lists h2 {
  font-size: var(--text-lg);
}

.more {
  margin-top: var(--space-4);
}
</style>
