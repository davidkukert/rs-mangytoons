<script setup lang="ts">
import { SET_COMMENTS_ENABLED, WORK_COMMENTS } from '~/graphql/operations'

/** Turns the comments of one work on or off. */
const props = defineProps<{ workId: string }>()
const api = useApi()
const state = useAsync(async () => await api.request<{ workCommentsEnabled: boolean }>(WORK_COMMENTS, { w: props.workId }))
const on = computed(() => state.data.value?.workCommentsEnabled ?? true)
const busy = ref(false)
async function toggle() {
  busy.value = true
  const next = !on.value
  if (await withFeedback(() => api.request(SET_COMMENTS_ENABLED, { w: props.workId, e: next }), next ? 'Comentários ligados na obra.' : 'Comentários desligados na obra.')) await state.refresh()
  busy.value = false
}
</script>

<template>
  <section
    v-if="state.data.value"
    class="card"
    aria-labelledby="comentarios-obra"
  >
    <h2 id="comentarios-obra">
      Comentários
    </h2>
    <p>
      {{ on ? 'Os leitores podem comentar nos capítulos desta obra.' : 'Desligados nesta obra. O que foi escrito volta quando você ligar de novo.' }}
    </p>
    <UiButton
      size="sm"
      :loading="busy"
      @click="toggle"
    >
      {{ on ? 'Desligar comentários' : 'Ligar comentários' }}
    </UiButton>
  </section>
</template>

<style scoped>
.card {
  margin-top: var(--space-4);
}

h2 {
  margin: 0 0 var(--space-2);
  font-size: var(--text-lg);
}
</style>
