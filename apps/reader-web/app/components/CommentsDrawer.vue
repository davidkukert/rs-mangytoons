<script setup lang="ts">
import { MessageCircle } from 'lucide-vue-next'
import { ADD_COMMENT, COMMENT, COMMENTS } from '~/graphql/operations'
import type { CommentSpace, Connection, ReaderComment } from '~/graphql/types'

/** The comments of a chapter, loaded when first opened. */
const open = defineModel<boolean>('open', { default: false })
const props = defineProps<{
  chapterId: string
  space: CommentSpace
  /** a comment to show first, with its replies */
  first?: string | null
}>()
const emit = defineEmits<{ count: [number] }>()

const api = useApi()
const route = useRoute()
const { signedIn } = useSession()
const canWrite = computed(() => signedIn.value && !props.space.suspension)

const rows = ref<ReaderComment[]>([])
const cursor = ref<string | null>(null)
const more = ref(false)
const page = useAsync(async () => {
  if (props.first && !rows.value.length) {
    const { comment } = await api.request<{ comment: ReaderComment | null }>(COMMENT, { id: props.first })
    if (comment) rows.value.push(comment)
  }
  const { comments: c } = await api.request<{ comments: Connection<ReaderComment> }>(COMMENTS, { id: props.chapterId, after: cursor.value })
  // comments sent in the meantime are at the top already
  const known = new Set(rows.value.map(r => r.id))
  rows.value.push(...c.nodes.filter(r => !known.has(r.id)))
  cursor.value = c.pageInfo.endCursor
  more.value = c.pageInfo.hasNextPage
  return true
}, { immediate: false })
watch(open, (v) => {
  if (v && !page.data.value && !page.pending.value) void page.refresh()
}, { immediate: true })

async function add(body: string, spoiler: boolean) {
  const d = await api.request<{ addComment: ReaderComment }>(ADD_COMMENT, { i: { chapterId: props.chapterId, body, spoiler } })
  rows.value.unshift(d.addComment)
  emit('count', 1)
}
</script>

<template>
  <UiDrawer
    v-model:open="open"
    :title="space.count ? `Comentários (${space.count})` : 'Comentários'"
  >
    <div class="comments">
      <p
        v-if="!signedIn"
        class="note"
      >
        <NuxtLink :to="{ path: '/entrar', query: { next: route.fullPath } }">
          Entre na sua conta
        </NuxtLink>
        para comentar.
      </p>
      <p
        v-else-if="space.suspension"
        class="note"
      >
        Você está sem comentar {{ space.suspension.until ? `até ${formatDateTime(space.suspension.until)}` : 'por tempo indeterminado' }}, por decisão da moderação.
        <NuxtLink to="/termos#convivencia">Regras de convivência</NuxtLink>
      </p>
      <CommentForm
        v-else
        label="Seu comentário"
        :send="add"
      />
      <ul
        v-if="rows.length"
        class="list"
        aria-label="Comentários"
      >
        <CommentItem
          v-for="(c, i) in rows"
          :key="c.id"
          :comment="c"
          :chapter-id="chapterId"
          :can-write="canWrite"
          :expanded="c.id === first"
          @update="rows[i] = $event"
          @remove="rows.splice(i, 1)"
          @count="emit('count', $event)"
        />
      </ul>
      <UiEmptyState
        v-else-if="page.data.value"
        :icon="MessageCircle"
        title="Nenhum comentário ainda"
        description="O que você achou do capítulo?"
      />
      <StateBlock
        v-if="page.pending.value || page.error.value"
        :pending="page.pending.value"
        :error="page.error.value"
        @retry="page.refresh"
      />
      <UiButton
        v-else-if="more"
        block
        @click="page.refresh"
      >
        Carregar mais
      </UiButton>
    </div>
  </UiDrawer>
</template>

<style scoped>
.comments {
  display: grid;
  gap: var(--space-6);
}

.note {
  margin: 0;
  padding: var(--space-3);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-md);
  color: var(--muted);
  font-size: var(--text-sm);
}

.list {
  display: grid;
  gap: var(--space-6);
  margin: 0;
  padding: 0;
  list-style: none;
}
</style>
