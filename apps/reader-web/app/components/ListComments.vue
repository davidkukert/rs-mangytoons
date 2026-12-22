<script setup lang="ts">
import { COMMENT_SPACE, SET_LIST_COMMENTS } from '~/graphql/operations'
import type { CommentSpace } from '~/graphql/types'

/** The comments of a public list, below its works. The owner turns them on and off. */
const enabled = defineModel<boolean>('enabled', { required: true })
const props = defineProps<{ id: string, mine: boolean }>()

const api = useApi()
const route = useRoute()
const toast = useUiToast()
/** the answered comment, from a notice */
const first = computed(() => (typeof route.query.comentario === 'string' ? route.query.comentario : null))
const space = useAsync(async () => (await api.request<{ commentSpace: CommentSpace }>(COMMENT_SPACE, { listId: props.id })).commentSpace)
const box = ref<HTMLElement | null>(null)
watch(() => !!space.data.value, (ready) => {
  if (ready && first.value) nextTick(() => box.value?.scrollIntoView())
})

const saving = ref(false)
async function toggle() {
  if (saving.value) return
  saving.value = true
  try {
    const d = await api.request<{ setListComments: { commentsEnabled: boolean } }>(SET_LIST_COMMENTS, { id: props.id, e: !enabled.value })
    enabled.value = d.setListComments.commentsEnabled
    await space.refresh()
  }
  catch (e) {
    toast.push({ title: 'Não foi possível salvar', description: errorMessage(e), tone: 'danger' })
  }
  finally {
    saving.value = false
  }
}
</script>

<template>
  <!-- off in the whole site: nothing to say or to turn on -->
  <section
    v-if="space.data.value && (space.data.value.enabled || (mine && !enabled))"
    ref="box"
    class="talk"
    aria-labelledby="comentarios"
  >
    <div class="top">
      <h2 id="comentarios">
        Comentários{{ space.data.value.count ? ` (${space.data.value.count})` : '' }}
      </h2>
      <UiButton
        v-if="mine"
        size="sm"
        variant="ghost"
        :loading="saving"
        @click="toggle"
      >
        {{ enabled ? 'Desligar comentários' : 'Ligar comentários' }}
      </UiButton>
    </div>
    <CommentsPanel
      v-if="space.data.value.enabled"
      :key="first ?? ''"
      :place="{ listId: id }"
      :space="space.data.value"
      :first="first"
      @count="space.data.value.count += $event"
    />
    <p v-else>
      Desligados por você. O que já foi escrito volta quando você ligar de novo.
    </p>
  </section>
</template>

<style scoped>
.talk {
  max-width: 48rem;
  margin-top: var(--space-8);
  padding-top: var(--space-6);
  border-top: var(--border-width) solid var(--border);
  scroll-margin-top: var(--space-16);
}

.top {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  align-items: center;
  justify-content: space-between;
  margin-bottom: var(--space-4);
}

h2 {
  margin: 0;
  font-size: var(--text-xl);
}

p {
  margin: 0;
  color: var(--muted);
}
</style>
