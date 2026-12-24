<script setup lang="ts">
import { REVIEW_CHAPTER } from '~/graphql/operations'
import type { ChapterReview } from '~/utils/groups'

/** What a group sent, or why it came back. The team of the site decides here (`decide`), with the pages in sight. */
const props = defineProps<{ chapterId: string, review: ChapterReview, decide: boolean }>()
const emit = defineEmits<{ decided: [] }>()
const { confirm } = useConfirm()
const { refresh } = usePendingCounts()
const waiting = computed(() => props.review.state === 'WAITING')
const later = computed(() => !!props.review.publishAt && Date.parse(props.review.publishAt) > Date.now())
const returning = ref(false)
const busy = ref(false)

async function send(approve: boolean, note: string, done: string) {
  await useApi().request(REVIEW_CHAPTER, { id: props.chapterId, a: approve, n: note })
  useToast().ok(done)
  emit('decided')
  void refresh()
}
async function approve() {
  const message = later.value ? `O capítulo será publicado em ${formatDateTime(props.review.publishAt)}, como o grupo pediu.` : 'O capítulo ficará visível para os leitores (se a obra estiver publicada).'
  if (!await confirm({ title: 'Aprovar o capítulo?', message, confirmLabel: 'Aprovar' })) return
  busy.value = true
  try {
    await send(true, '', later.value ? 'Aprovado e agendado.' : 'Aprovado e publicado.')
  }
  catch (e) {
    useToast().error(e)
  }
  busy.value = false
}
</script>

<template>
  <section
    class="card review"
    aria-label="Revisão"
  >
    <template v-if="waiting">
      <p>
        <strong>Em revisão.</strong>
        Enviado {{ relativeTime(review.submittedAt) }}{{ review.submittedBy ? ` por ${review.submittedBy}` : '' }}{{ review.group ? `, do grupo ${review.group.name}` : '' }}, com a declaração de autorização.
        {{ later ? `Para publicar em ${formatDateTime(review.publishAt)}.` : 'Para publicar assim que for aprovado.' }}
      </p>
      <div
        v-if="decide"
        class="row"
      >
        <UiButton
          variant="primary"
          :loading="busy"
          @click="approve"
        >
          {{ later ? 'Aprovar e agendar' : 'Aprovar e publicar' }}
        </UiButton>
        <UiButton @click="returning = true">
          Devolver
        </UiButton>
      </div>
    </template>
    <p v-else>
      <strong>Devolvido para ajustes:</strong> {{ review.note }}
    </p>
    <ReasonDialog
      v-model:open="returning"
      title="Devolver o capítulo"
      hint="O grupo recebe este texto."
      label="O que precisa mudar"
      confirm-label="Devolver"
      :action="note => send(false, note, 'Capítulo devolvido ao grupo.')"
    />
  </section>
</template>

<style scoped>
.review {
  display: grid;
  gap: var(--space-3);
  margin-bottom: var(--space-4);
}

p {
  margin: 0;
  overflow-wrap: anywhere;
  white-space: pre-line;
}
</style>
