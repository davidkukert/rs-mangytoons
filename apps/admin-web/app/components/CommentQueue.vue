<script setup lang="ts">
import { MessageCircle } from 'lucide-vue-next'
import { COMMENT_QUEUE, MODERATE_COMMENT, SUSPEND_COMMENTER } from '~/graphql/operations'
import type { Connection } from '~/graphql/types'
import { COMMENT_REASON_LABEL, highlight, type ModeratedComment } from '~/utils/comments'

/** Comments reported or with banned words, and the ones already hidden. */
const api = useApi()
const { confirm } = useConfirm()
const pending = usePendingCounts()
const { can } = useSession()

const status = ref<'PENDING' | 'HIDDEN'>('PENDING')
const list = usePagedList<ModeratedComment>(async after =>
  (await api.request<{ commentQueue: Connection<ModeratedComment> }>(COMMENT_QUEUE, { s: status.value, after })).commentQueue, [status])
const refresh = () => Promise.all([list.refresh(), pending.refresh()])

const DONE = {
  KEEP: 'Comentário mantido.',
  MARK_SPOILER: 'Comentário marcado como spoiler.',
  HIDE: 'Comentário oculto.',
  RESTORE: 'Comentário de volta ao capítulo.',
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

// ----- suspending who wrote it --------------------------------------------------------------
const target = ref<ModeratedComment['author']>(null)
const dialog = ref(false)
const days = ref('7')
const reason = ref('')
function askSuspend(author: ModeratedComment['author']) {
  target.value = author
  days.value = '7'
  reason.value = ''
  dialog.value = true
}
const suspending = ref(false)
async function suspend() {
  suspending.value = true
  const ok = await withFeedback(() => api.request(SUSPEND_COMMENTER, { u: target.value!.id, d: Number(days.value) || null, r: reason.value }), 'Pessoa suspensa de comentar.')
  suspending.value = false
  if (!ok) return
  dialog.value = false
  await refresh()
}
const chapterOf = (c: ModeratedComment) => chapterLabel({ displayNumber: c.chapterDisplayNumber, title: c.chapterTitle })
const who = (c: ModeratedComment) => c.author?.displayName ?? 'Conta removida'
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
        <li
          v-for="c in list.rows.value"
          :key="c.id"
          class="card"
        >
          <div>
            <p class="who">
              <strong>{{ who(c) }}</strong>
              <NuxtLink
                v-if="c.author && can('users.read')"
                :to="`/usuarios/${c.author.id}`"
              >
                @{{ c.author.username }}
              </NuxtLink>
              <span
                v-else-if="c.author"
                class="muted"
              >@{{ c.author.username }}</span>
              <span
                v-if="c.author?.suspended"
                class="badge"
              >Suspensa de comentar</span>
            </p>
            <p class="muted">
              {{ c.workTitle }}, {{ chapterOf(c) }} · {{ c.isReply ? 'resposta' : 'comentário' }} {{ relativeTime(c.createdAt) }}{{ c.editedAt ? ' · editado' : '' }}
            </p>
          </div>
          <p class="body">
            <template
              v-for="(p, i) in highlight(c.body, c.words)"
              :key="i"
            >
              <mark v-if="p.hit">{{ p.text }}</mark><template v-else>
                {{ p.text }}
              </template>
            </template>
          </p>
          <ul
            v-if="c.words.length || c.reports.length || c.spoiler"
            class="tags"
            aria-label="Motivos"
          >
            <li v-if="c.words.length">
              Palavra proibida: {{ c.words.join(', ') }}
            </li>
            <li
              v-for="r in c.reports"
              :key="r.reason"
            >
              {{ COMMENT_REASON_LABEL[r.reason] ?? r.reason }}: {{ r.count === 1 ? '1 denúncia' : `${r.count} denúncias` }}
            </li>
            <li v-if="c.spoiler">
              Marcado como spoiler
            </li>
          </ul>
          <div
            class="buttons"
            role="group"
            :aria-label="`Comentário de ${who(c)}`"
          >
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
              v-if="c.author && !c.author.suspended"
              variant="ghost"
              size="sm"
              @click="askSuspend(c.author)"
            >
              Suspender pessoa
            </UiButton>
          </div>
        </li>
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

    <UiDialog
      v-model:open="dialog"
      :title="`Suspender ${target?.displayName ?? ''} de comentar`"
      size="sm"
    >
      <form
        id="suspender"
        class="suspend"
        @submit.prevent="suspend"
      >
        <p>A pessoa continua lendo e pode apagar o que escreveu, mas não comenta nem edita.</p>
        <UiField label="Por quanto tempo">
          <template #default="{ id }">
            <select
              :id="id"
              v-model="days"
              class="input"
            >
              <option value="1">
                1 dia
              </option>
              <option value="7">
                7 dias
              </option>
              <option value="30">
                30 dias
              </option>
              <option value="">
                Até alguém liberar
              </option>
            </select>
          </template>
        </UiField>
        <UiField
          label="Motivo (opcional)"
          hint="Só a equipe vê; fica na auditoria."
        >
          <UiInput
            v-model="reason"
            maxlength="500"
          />
        </UiField>
      </form>
      <template #footer>
        <UiButton
          variant="ghost"
          @click="dialog = false"
        >
          Cancelar
        </UiButton>
        <UiButton
          variant="danger"
          type="submit"
          form="suspender"
          :loading="suspending"
        >
          Suspender
        </UiButton>
      </template>
    </UiDialog>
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

.card {
  display: grid;
  gap: var(--space-3);
}

.card p,
.suspend p {
  margin: 0;
}

.card .muted {
  font-size: var(--text-sm);
}

.who {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0 var(--space-2);
}

.body {
  overflow-wrap: anywhere;
  white-space: pre-line;
}

mark {
  padding: 0 var(--space-0-5);
  border-radius: var(--radius-sm);
  background: var(--warn-soft);
  color: var(--fg);
  font-weight: var(--weight-bold);
}

.tags {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1) var(--space-4);
  margin: 0;
  padding: 0;
  color: var(--muted);
  font-size: var(--text-sm);
  list-style: none;
}

.buttons {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}

.suspend {
  display: grid;
  gap: var(--space-4);
}

.suspend .field {
  margin: 0;
}

.more {
  margin-top: var(--space-4);
}
</style>
