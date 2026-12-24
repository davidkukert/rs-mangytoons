<script setup lang="ts">
import { REPORT_GROUP } from '~/graphql/operations'

/** Tells the team of the site that something is wrong with a translation group. */
const props = defineProps<{ id: string }>()
const open = defineModel<boolean>('open', { default: false })
const toast = useUiToast()
const REASONS = {
  LINK: 'Um link leva a algo perigoso ou enganoso',
  IMPERSONATION: 'Finge ser outro grupo',
  CONTENT: 'Nome, texto ou imagem ofensivos',
  OTHER: 'Outro motivo',
}
const reason = ref<keyof typeof REASONS>('LINK')
const details = ref('')
const sending = ref(false)
const error = ref<unknown>(null)
watch(open, (v) => {
  if (!v) return
  details.value = ''
  error.value = null
})
async function send() {
  sending.value = true
  error.value = null
  try {
    await useApi().request(REPORT_GROUP, { id: props.id, r: reason.value, d: details.value })
    open.value = false
    toast.push({ title: 'Denúncia enviada', description: 'A equipe do site vai avaliar.', tone: 'ok' })
  }
  catch (e) {
    error.value = e
  }
  sending.value = false
}
</script>

<template>
  <UiDialog
    v-model:open="open"
    title="Denunciar grupo"
    description="O grupo não fica sabendo quem denunciou. Para uso sem autorização de uma obra, use a página Direitos autorais."
    size="sm"
  >
    <form
      id="denunciar-grupo"
      @submit.prevent="send"
    >
      <UiField
        v-slot="f"
        label="Motivo"
      >
        <select
          :id="f.id"
          v-model="reason"
          class="input"
        >
          <option
            v-for="(label, key) in REASONS"
            :key="key"
            :value="key"
          >
            {{ label }}
          </option>
        </select>
      </UiField>
      <UiField
        v-slot="f"
        label="Detalhes (opcional)"
        :error="error ? errorMessage(error) : null"
      >
        <textarea
          :id="f.id"
          v-model="details"
          class="input"
          rows="3"
          maxlength="500"
          :aria-describedby="f.describedBy"
        />
      </UiField>
    </form>
    <template #footer>
      <UiButton
        variant="ghost"
        @click="open = false"
      >
        Cancelar
      </UiButton>
      <UiButton
        variant="primary"
        type="submit"
        form="denunciar-grupo"
        :loading="sending"
      >
        Denunciar
      </UiButton>
    </template>
  </UiDialog>
</template>
