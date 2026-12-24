<script setup lang="ts">
import { CONTEST_TAKEDOWN, TAKEDOWNS } from '~/graphql/operations'

/** What keeps this work, or chapters of it, down, and the answer to that. */
const props = defineProps<{ workId: string }>()
interface Takedown { id: string, number: number, chapters: string, decidedAt: string, contest: string, contestedAt: string | null, contestAnswer: string | null }
const api = useApi()
const list = useAsync(async () => (await api.request<{ takedowns: Takedown[] }>(TAKEDOWNS, { w: props.workId })).takedowns)

const open = ref<Takedown | null>(null)
const text = ref('')
const busy = ref(false)
async function contest() {
  if (!open.value) return
  busy.value = true
  if (await withFeedback(() => api.request(CONTEST_TAKEDOWN, { id: open.value!.id, t: text.value }), 'Contestação enviada. Quem cuida dos pedidos vai analisar.')) {
    open.value = null
    await list.refresh()
  }
  busy.value = false
}
function start(t: Takedown) {
  text.value = ''
  open.value = t
}
</script>

<template>
  <div class="downs">
    <div
      v-for="t in list.data.value ?? []"
      :key="t.id"
      class="alert alert-error"
    >
      <div>
        <p>
          <strong>{{ t.chapters ? `${claimedChapters(t.chapters)} fora do ar` : 'Obra fora do ar' }}</strong> desde {{ formatDateTime(t.decidedAt) }}, por direitos autorais (pedido nº {{ t.number }}). Não dá para publicar sem uma nova decisão.
        </p>
        <p v-if="t.contestAnswer">
          Contestação recusada: {{ t.contestAnswer }}
        </p>
        <p v-else-if="t.contestedAt">
          Contestado em {{ formatDateTime(t.contestedAt) }}. Esperando a resposta.
        </p>
        <UiButton
          v-else
          size="sm"
          :aria-label="`Contestar o pedido nº ${t.number}`"
          @click="start(t)"
        >
          Contestar
        </UiButton>
      </div>
    </div>
    <UiDialog
      :open="!!open"
      :title="`Contestar o pedido nº ${open?.number ?? ''}`"
      size="sm"
      @update:open="v => { if (!v) open = null }"
    >
      <form
        id="contestar"
        @submit.prevent="contest"
      >
        <UiField
          label="Por que o conteúdo pode ser publicado"
          hint="Cite a autorização: contrato, licença ou e-mail do titular. Só dá para contestar uma vez."
        >
          <UiTextarea
            v-model="text"
            rows="6"
            minlength="20"
            maxlength="4000"
            required
          />
        </UiField>
      </form>
      <template #footer>
        <UiButton
          variant="ghost"
          @click="open = null"
        >
          Cancelar
        </UiButton>
        <UiButton
          variant="primary"
          type="submit"
          form="contestar"
          :loading="busy"
        >
          Enviar contestação
        </UiButton>
      </template>
    </UiDialog>
  </div>
</template>

<style scoped>
.downs {
  display: grid;
  gap: var(--space-3);
}

.alert {
  margin-bottom: var(--space-3);
}

.alert > div {
  display: grid;
  gap: var(--space-2);
  justify-items: start;
  min-width: 0;
  overflow-wrap: anywhere;
}

p {
  margin: 0;
}
</style>
