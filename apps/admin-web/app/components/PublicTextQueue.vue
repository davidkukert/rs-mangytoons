<script setup lang="ts">
import { ListOrdered, UserRound } from 'lucide-vue-next'
import { LIST_QUEUE, MODERATE_LIST, MODERATE_PROFILE, PROFILE_QUEUE } from '~/graphql/operations'
import type { Connection } from '~/graphql/types'
import type { ModeratedText } from '~/utils/comments'

/** Readers' public lists or profiles waiting for approval or reported, and the ones hidden. */
const props = defineProps<{ of: 'lists' | 'profiles' }>()
const lists = props.of === 'lists'
const QUEUE = lists ? LIST_QUEUE : PROFILE_QUEUE
const MODERATE = lists ? MODERATE_LIST : MODERATE_PROFILE
const T = lists
  ? { published: 'Lista publicada.', kept: 'Lista mantida.', refused: 'Lista recusada: voltou a ser privada.', hidden: 'Lista oculta.', restored: 'Lista restaurada.', meta: ['Oculta', 'Publicada'], one: 'Lista', queue: 'Listas para moderar', filter: 'Ocultas', empty: ['Nenhuma lista oculta', 'Listas com palavras proibidas esperam aqui antes de serem publicadas, junto com as denunciadas.', 'As listas que você ocultar aparecem aqui e podem ser restauradas.'] as const }
  : { published: 'Perfil publicado.', kept: 'Perfil mantido.', refused: 'Perfil recusado: a página foi desligada.', hidden: 'Perfil oculto.', restored: 'Perfil restaurado.', meta: ['Oculto', 'Publicado'], one: 'Perfil', queue: 'Perfis para moderar', filter: 'Ocultos', empty: ['Nenhum perfil oculto', 'Perfis com palavras proibidas no nome ou no texto esperam aqui antes de serem publicados, junto com os denunciados.', 'Os perfis que você ocultar aparecem aqui e podem ser restaurados.'] as const }
const api = useApi()
const pending = usePendingCounts()

const status = ref<'PENDING' | 'HIDDEN'>('PENDING')
const list = usePagedList<ModeratedText>(async after =>
  (await api.request<{ queue: Connection<ModeratedText> }>(QUEUE, { s: status.value, after })).queue, [status])
const refresh = () => Promise.all([list.refresh(), pending.refresh()])

const busy = ref<string | null>(null)
async function decide(l: ModeratedText, decision: 'APPROVE' | 'REFUSE' | 'HIDE' | 'RESTORE') {
  const done = { APPROVE: l.awaitsApproval ? T.published : T.kept, REFUSE: T.refused, HIDE: T.hidden, RESTORE: T.restored }
  busy.value = l.id
  await withFeedback(() => api.request(MODERATE, { id: l.id, v: l.version, d: decision }), done[decision])
  busy.value = null
  // also after a failure: the owner may have edited it
  await refresh()
}
const suspending = ref<ModeratedText['author'] | null>(null)
const metaOf = (l: ModeratedText) => `${l.hidden ? T.meta[0] : l.awaitsApproval ? 'Esperando aprovação' : T.meta[1]} · última mudança ${relativeTime(l.updatedAt)}`
</script>

<template>
  <div>
    <div class="toolbar">
      <div class="field">
        <label :for="`fila-${of}`">Mostrar</label>
        <select
          :id="`fila-${of}`"
          v-model="status"
          class="input"
        >
          <option value="PENDING">
            Para avaliar
          </option>
          <option value="HIDDEN">
            {{ T.filter }}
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
        :aria-label="T.queue"
      >
        <ModerationCard
          v-for="l in list.rows.value"
          :key="l.id"
          :author="l.author"
          :meta="metaOf(l)"
          :label="`${T.one} ${l.title}`"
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
        :icon="lists ? ListOrdered : UserRound"
        :title="status === 'PENDING' ? 'Nada para avaliar' : T.empty[0]"
        :description="status === 'PENDING' ? T.empty[1] : T.empty[2]"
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
