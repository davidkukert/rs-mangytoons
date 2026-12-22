<script setup lang="ts">
import { DOWNLOADS_ALLOWED, SET_DOWNLOADS_ALLOWED } from '~/graphql/operations'

/** Whether subscribers may keep chapters of the work to read offline. */
const props = defineProps<{ workId: string }>()
const api = useApi()
const state = useAsync(async () => await api.request<{ downloadsAllowed: boolean }>(DOWNLOADS_ALLOWED, { w: props.workId }))
const on = computed(() => state.data.value?.downloadsAllowed ?? true)
const busy = ref(false)
async function toggle() {
  busy.value = true
  const next = !on.value
  if (await withFeedback(() => api.request(SET_DOWNLOADS_ALLOWED, { w: props.workId, a: next }), next ? 'Downloads permitidos na obra.' : 'Downloads proibidos na obra.')) await state.refresh()
  busy.value = false
}
</script>

<template>
  <section
    v-if="state.data.value"
    class="card"
    aria-labelledby="downloads-obra"
  >
    <h2 id="downloads-obra">
      Leitura offline
    </h2>
    <p>
      {{ on ? 'Assinantes podem baixar os capítulos desta obra por 30 dias. Proíba se a autorização do titular não incluir isso.' : 'Proibida nesta obra. O que já foi baixado é apagado quando o leitor se conecta.' }}
    </p>
    <UiButton
      size="sm"
      :loading="busy"
      @click="toggle"
    >
      {{ on ? 'Proibir downloads' : 'Permitir downloads' }}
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
