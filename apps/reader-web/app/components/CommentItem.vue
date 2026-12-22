<script setup lang="ts">
import { Ban, Flag, Pencil, Trash2 } from 'lucide-vue-next'
import { ADD_COMMENT, COMMENT_REPLIES, DELETE_COMMENT, EDIT_COMMENT, REPORT_COMMENT } from '~/graphql/operations'
import type { Connection, ReaderComment } from '~/graphql/types'

/** One comment with its actions and, for the first level, its replies. */
defineOptions({ name: 'CommentItem' })
const props = defineProps<{
  comment: ReaderComment
  chapterId: string
  /** may the viewer write here */
  canWrite: boolean
  isReply?: boolean
  /** start with the replies open */
  expanded?: boolean
}>()
const emit = defineEmits<{ update: [ReaderComment], remove: [], count: [number] }>()

const api = useApi()
const toast = useUiToast()
const { signedIn } = useSession()

const revealed = ref(false)
const covered = computed(() => (props.comment.spoiler || props.comment.blocked) && !props.comment.mine && !revealed.value)
const blocking = ref(false)
function blocked() {
  revealed.value = false
  emit('update', { ...props.comment, blocked: true })
}
const PLACEHOLDER = { VISIBLE: '', HIDDEN: 'Comentário oculto pela moderação.', DELETED: 'Comentário excluído.' }

/** what is open below the text */
const panel = ref<'edit' | 'delete' | 'report' | 'reply' | null>(null)
const root = ref<HTMLElement | null>(null)
async function close() {
  panel.value = null
  // the button that opened it, or the comment itself
  await nextTick()
  root.value?.querySelector<HTMLElement>('.actions button')?.focus()
}
const whose = computed(() => props.comment.author ?? 'conta removida')

async function edit(body: string, spoiler: boolean) {
  const d = await api.request<{ editComment: ReaderComment }>(EDIT_COMMENT, { id: props.comment.id, body, spoiler })
  emit('update', d.editComment)
  void close()
}

const busy = ref(false)
const reason = ref('OFFENSIVE')
async function run(fn: () => Promise<unknown>) {
  if (busy.value) return
  busy.value = true
  try {
    await fn()
  }
  catch (e) {
    toast.push({ title: errorMessage(e), tone: 'danger' })
  }
  finally {
    busy.value = false
  }
}
const remove = () => run(async () => {
  await api.request(DELETE_COMMENT, { id: props.comment.id })
  toast.push({ title: 'Comentário excluído', tone: 'ok' })
  if (props.comment.state === 'VISIBLE') emit('count', -1)
  if (props.comment.replyCount) {
    panel.value = null
    emit('update', { ...props.comment, state: 'DELETED', body: null, author: null })
  }
  else emit('remove')
})
const report = () => run(async () => {
  await api.request(REPORT_COMMENT, { id: props.comment.id, reason: reason.value })
  toast.push({ title: 'Denúncia enviada', description: 'A moderação vai avaliar o comentário.', tone: 'ok' })
  emit('update', { ...props.comment, reported: true })
  panel.value = null
})

// ----- replies, loaded when asked for ----------------------------------------------------
const replies = ref<ReaderComment[]>([])
const open = ref(false)
const cursor = ref<string | null>(null)
const more = ref(false)
const loadReplies = () => run(async () => {
  const { commentReplies: c } = await api.request<{ commentReplies: Connection<ReaderComment> }>(COMMENT_REPLIES, { id: props.comment.id, after: cursor.value })
  // one sent in the meantime may be here already
  const known = new Set(replies.value.map(r => r.id))
  replies.value.push(...c.nodes.filter(r => !known.has(r.id)))
  cursor.value = c.pageInfo.endCursor
  more.value = c.pageInfo.hasNextPage
  open.value = true
})
onMounted(() => {
  if (props.expanded && props.comment.replyCount) void loadReplies()
})
async function reply(body: string, spoiler: boolean) {
  const d = await api.request<{ addComment: ReaderComment }>(ADD_COMMENT, { i: { chapterId: props.chapterId, parentId: props.comment.id, body, spoiler } })
  if (!open.value && props.comment.replyCount) await loadReplies()
  open.value = true
  if (!replies.value.some(r => r.id === d.addComment.id)) replies.value.push(d.addComment)
  emit('update', { ...props.comment, replyCount: props.comment.replyCount + 1 })
  emit('count', 1)
  void close()
}
function onReplyCount(n: number) {
  emit('update', { ...props.comment, replyCount: Math.max(0, props.comment.replyCount + n) })
  emit('count', n)
}
</script>

<template>
  <li
    ref="root"
    class="comment"
  >
    <UserAvatar
      class="avatar"
      :name="comment.author"
    />
    <div class="content">
      <p class="meta">
        <strong>
          <NuxtLink
            v-if="comment.authorProfileId"
            :to="`/pessoas/${comment.authorProfileId}`"
          >{{ comment.author }}</NuxtLink>
          <template v-else>{{ comment.author ?? (comment.body ? 'Conta removida' : 'Comentário') }}</template>
        </strong>
        <span
          v-if="comment.mine"
          class="badge"
        >Você</span>
        <time
          :datetime="comment.createdAt"
          :title="formatDateTime(comment.createdAt)"
        >{{ relativeTime(comment.createdAt) }}<template v-if="comment.editedAt && comment.body"> · editado</template></time>
      </p>
      <CommentForm
        v-if="panel === 'edit' && comment.body"
        label="Editar comentário"
        submit-label="Salvar"
        :initial="{ body: comment.body, spoiler: comment.spoiler }"
        inline
        :send="edit"
        @cancel="close"
      />
      <template v-else>
        <p
          v-if="comment.state !== 'VISIBLE'"
          class="gone"
        >
          {{ PLACEHOLDER[comment.state] }}
          <template v-if="comment.body">
            Só você ainda o vê.
          </template>
        </p>
        <p
          v-if="comment.body && covered && comment.blocked"
          class="gone"
        >
          Você bloqueou esta pessoa.
        </p>
        <UiButton
          v-if="comment.body && covered"
          size="sm"
          class="cover"
          @click="revealed = true"
        >
          {{ comment.blocked ? 'Mostrar comentário' : 'Mostrar spoiler' }}
        </UiButton>
        <p
          v-else-if="comment.body"
          class="body"
        >
          <span
            v-if="comment.spoiler"
            class="badge"
          >Spoiler</span>
          {{ comment.body }}
        </p>
      </template>

      <div
        v-if="panel === 'delete'"
        class="ask"
        role="group"
        aria-label="Excluir comentário"
      >
        <span>Excluir para sempre?</span>
        <UiButton
          variant="danger"
          size="sm"
          :loading="busy"
          @click="remove"
        >
          Excluir
        </UiButton>
        <UiButton
          variant="ghost"
          size="sm"
          @click="close"
        >
          Cancelar
        </UiButton>
      </div>
      <form
        v-else-if="panel === 'report'"
        class="ask"
        aria-label="Denunciar comentário"
        @submit.prevent="report"
      >
        <label :for="`motivo-${comment.id}`">Motivo</label>
        <select
          :id="`motivo-${comment.id}`"
          v-model="reason"
          class="input"
        >
          <option
            v-for="r in REPORT_REASONS"
            :key="r.value"
            :value="r.value"
          >
            {{ r.label }}
          </option>
        </select>
        <UiButton
          variant="primary"
          size="sm"
          type="submit"
          :loading="busy"
        >
          Denunciar
        </UiButton>
        <UiButton
          variant="ghost"
          size="sm"
          @click="close"
        >
          Cancelar
        </UiButton>
      </form>

      <div
        v-if="panel === null || panel === 'reply'"
        class="actions"
      >
        <UiButton
          v-if="!isReply && canWrite && comment.state === 'VISIBLE'"
          variant="ghost"
          size="sm"
          :aria-expanded="panel === 'reply'"
          @click="panel = panel === 'reply' ? null : 'reply'"
        >
          Responder
        </UiButton>
        <UiButton
          v-if="!isReply && comment.replyCount && !open"
          variant="ghost"
          size="sm"
          :loading="busy"
          @click="loadReplies"
        >
          {{ comment.replyCount === 1 ? 'Ver 1 resposta' : `Ver ${comment.replyCount} respostas` }}
        </UiButton>
        <span
          v-if="comment.reported && comment.body"
          class="reported"
        >Denunciado</span>
        <template v-if="comment.body && comment.mine">
          <UiIconButton
            v-if="canWrite && comment.state === 'VISIBLE'"
            :icon="Pencil"
            label="Editar seu comentário"
            size="sm"
            @click="panel = 'edit'"
          />
          <UiIconButton
            :icon="Trash2"
            label="Excluir seu comentário"
            size="sm"
            @click="panel = 'delete'"
          />
        </template>
        <UiIconButton
          v-else-if="comment.body && signedIn && !comment.reported"
          :icon="Flag"
          :label="`Denunciar comentário de ${whose}`"
          size="sm"
          @click="panel = 'report'"
        />
        <UiIconButton
          v-if="comment.body && comment.author && signedIn && !comment.mine && !comment.blocked"
          :icon="Ban"
          :label="`Bloquear ${comment.author}`"
          size="sm"
          @click="blocking = true"
        />
      </div>
      <CommentForm
        v-if="panel === 'reply'"
        :label="`Responder a ${comment.author ?? 'conta removida'}`"
        submit-label="Responder"
        inline
        :send="reply"
        @cancel="close"
      />

      <ul
        v-if="open && replies.length"
        class="replies"
        aria-label="Respostas"
      >
        <CommentItem
          v-for="(r, i) in replies"
          :key="r.id"
          :comment="r"
          :chapter-id="chapterId"
          :can-write="canWrite"
          is-reply
          @update="replies[i] = $event"
          @remove="replies.splice(i, 1)"
          @count="onReplyCount"
        />
      </ul>
      <UiButton
        v-if="open && more"
        variant="ghost"
        size="sm"
        :loading="busy"
        @click="loadReplies"
      >
        Mais respostas
      </UiButton>
      <BlockDialog
        v-if="comment.author && !comment.mine"
        v-model:open="blocking"
        :name="comment.author"
        :person="{ commentId: comment.id }"
        @blocked="blocked"
      />
    </div>
  </li>
</template>

<style scoped>
.comment {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  gap: var(--space-3);
}

.content {
  display: grid;
  gap: var(--space-2);
  justify-items: start;
}

.content > form,
.replies {
  width: 100%;
}

.meta,
.body,
.gone {
  margin: 0;
}

.meta {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0 var(--space-2);
  font-size: var(--text-sm);
  overflow-wrap: anywhere;
}

.meta a {
  color: inherit;
}

.meta time,
.gone,
.reported {
  color: var(--muted);
  font-size: var(--text-sm);
}

.body {
  overflow-wrap: anywhere;
  white-space: pre-line;
}

.actions,
.ask {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-1) var(--space-2);
}

.actions:empty {
  display: none;
}

.ask {
  padding: var(--space-3);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-md);
  font-size: var(--text-sm);
}

.replies {
  display: grid;
  gap: var(--space-4);
  margin: 0;
  padding: 0;
  list-style: none;
}

/* less indentation: a phone has little width to give */
.replies .avatar {
  display: none;
}

.replies .comment {
  grid-template-columns: minmax(0, 1fr);
  padding-left: var(--space-3);
  border-left: 2px solid var(--border);
}
</style>
