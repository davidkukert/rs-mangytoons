<script setup lang="ts">
import { MessageCircle } from 'lucide-vue-next'
import { COMMENT_QUEUE, MODERATE_COMMENT, SET_COMMENTS_ENABLED } from '~/graphql/operations'
import type { Connection } from '~/graphql/types'
import type { ModeratedComment } from '~/utils/comments'

/** Comments reported or with banned words, and the ones already hidden. */
const api = useApi()
const { confirm } = useConfirm()
const pending = usePendingCounts()

const status = ref<'PENDING' | 'HIDDEN'>('PENDING')
const list = usePagedList<ModeratedComment>(async after =>
  (await api.request<{ commentQueue: Connection<ModeratedComment> }>(COMMENT_QUEUE, { s: status.value, after })).commentQueue, [status])
const refresh = () => Promise.all([list.refresh(), pending.refresh()])

const DONE = {
  KEEP: 'Comentário mantido.',
  MARK_SPOILER: 'Comentário marcado como spoiler.',
  HIDE: 'Comentário oculto.',
  RESTORE: 'Comentário de volta ao lugar.',
  DELETE: 'Comentário excluído.',
}
const busy = ref<string | null>(null)
async function decide(c: ModeratedComment, action: keyof typeof DONE) {
  if (action === 'DELETE' && !await confirm({ title: 'Excluir este comentário?', message: 'O texto é apagado e não pode ser recuperado. Para poder voltar atrás, use “Ocultar”.', confirmLabel: 'Excluir', danger: true })) return
  busy.value = c.id
  await withFeedback(() => api.request(MODERATE_COMMENT, { id: c.id, v: c.version, a: action }), DONE[action])
  busy.value = null
  // also after a failure: the author may have edited it
  await refresh()
}

async function toggleWork(c: ModeratedComment) {
  const on = !c.workCommentsEnabled
  if (!on && !await confirm({ title: `Desligar os comentários de “${c.workTitle}”?`, message: 'Eles somem de todos os capítulos da obra e ninguém comenta nela. Nada é apagado: tudo volta quando alguém religar, aqui ou em “Regras”.', confirmLabel: 'Desligar', danger: true })) return
  busy.value = c.id
  await withFeedback(() => api.request(SET_COMMENTS_ENABLED, { w: c.workId, e: on }), on ? 'Comentários da obra ligados.' : 'Comentários da obra desligados.')
  busy.value = null
  await refresh()
}

const suspending = ref<ModeratedComment['author']>(null)
const placeOf = (c: ModeratedComment) => c.listId ? `Lista “${c.listTitle}”` : `${c.workTitle}, ${chapterLabel({ displayNumber: c.chapterDisplayNumber ?? '', title: c.chapterTitle ?? '' })}`
const notesOf = (c: ModeratedComment) => [...(c.spoiler ? ['Marcado como spoiler'] : []), ...(c.workCommentsEnabled !== false ? [] : ['Comentários desligados na obra'])]
const metaOf = (c: ModeratedComment) => `${placeOf(c)} · ${c.isReply ? 'resposta' : 'comentário'} ${relativeTime(c.createdAt)}${c.editedAt ? ' · editado' : ''}`
</script>

<template>
  <div>
    <div class="toolbar">
      <div class="field">
        <label for="fila">Mostrar</label>
        <select
          id="fila"
          v-model="status"
          class="input"
        >
          <option value="PENDING">
            Para avaliar
          </option>
          <option value="HIDDEN">
            Ocultos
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
        class="comments"
        aria-label="Comentários para moderar"
      >
        <ModerationCard
          v-for="c in list.rows.value"
          :key="c.id"
          :author="c.author"
          :meta="metaOf(c)"
          :label="`Comentário de ${c.author?.displayName ?? 'Conta removida'}`"
          :words="c.words"
          :reports="c.reports"
          :notes="notesOf(c)"
          @suspend="suspending = $event"
        >
          <p>
            <MarkedText
              :text="c.body"
              :words="c.words"
            />
          </p>
          <template #actions>
            <template v-if="!c.hidden">
              <UiButton
                variant="primary"
                size="sm"
                :disabled="!!busy"
                @click="decide(c, 'KEEP')"
              >
                Manter
              </UiButton>
              <UiButton
                v-if="!c.spoiler"
                size="sm"
                :disabled="!!busy"
                @click="decide(c, 'MARK_SPOILER')"
              >
                Marcar spoiler
              </UiButton>
              <UiButton
                size="sm"
                :disabled="!!busy"
                @click="decide(c, 'HIDE')"
              >
                Ocultar
              </UiButton>
            </template>
            <UiButton
              v-else
              variant="primary"
              size="sm"
              :disabled="!!busy"
              @click="decide(c, 'RESTORE')"
            >
              Restaurar
            </UiButton>
            <UiButton
              variant="danger"
              size="sm"
              :disabled="!!busy"
              @click="decide(c, 'DELETE')"
            >
              Excluir
            </UiButton>
            <UiButton
              v-if="c.workId"
              variant="ghost"
              size="sm"
              :disabled="!!busy"
              :aria-label="`${c.workCommentsEnabled ? 'Desligar' : 'Religar'} comentários da obra ${c.workTitle}`"
              @click="toggleWork(c)"
            >
              {{ c.workCommentsEnabled ? 'Desligar' : 'Religar' }} comentários da obra
            </UiButton>
          </template>
        </ModerationCard>
      </ul>
      <UiEmptyState
        v-else
        :icon="MessageCircle"
        :title="status === 'PENDING' ? 'Nada para avaliar' : 'Nenhum comentário oculto'"
        :description="status === 'PENDING' ? 'Comentários denunciados ou com palavras proibidas aparecem aqui.' : 'Os comentários que você ocultar aparecem aqui e podem ser restaurados.'"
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
.comments {
  display: grid;
  gap: var(--space-4);
  max-width: 56rem;
  margin: 0;
  padding: 0;
  list-style: none;
}

.comments p {
  margin: 0;
}

.more {
  margin-top: var(--space-4);
}
</style>
