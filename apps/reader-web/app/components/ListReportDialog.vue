<script setup lang="ts">
import { REPORT_LIST } from '~/graphql/operations'

/** Asks the moderators to look at someone else's public list. */
const open = defineModel<boolean>('open', { default: false })
const props = defineProps<{ listId: string }>()
const emit = defineEmits<{ reported: [] }>()

const api = useApi()
const uid = useId()
const reason = ref('OFFENSIVE')
const sending = ref(false)
const error = ref<unknown>(null)
watch(open, v => v && (error.value = null))

async function send() {
  if (sending.value) return
  sending.value = true
  error.value = null
  try {
    await api.request(REPORT_LIST, { id: props.listId, r: reason.value })
    open.value = false
    emit('reported')
  }
  catch (e) {
    error.value = e
  }
  finally {
    sending.value = false
  }
}
</script>

<template>
  <UiDialog
    v-model:open="open"
    title="Denunciar lista"
    description="A moderação vai avaliar o nome e a descrição. Quem criou não fica sabendo quem denunciou."
    size="sm"
  >
    <form
      :id="`${uid}-form`"
      class="form"
      @submit.prevent="send"
    >
      <UiField label="Motivo">
        <template #default="{ id }">
          <select
            :id="id"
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
        </template>
      </UiField>
      <p
        v-if="error"
        class="field-error"
        role="alert"
      >
        {{ errorMessage(error) }}
      </p>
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
        :form="`${uid}-form`"
        :loading="sending"
      >
        Denunciar
      </UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.form .field {
  margin: 0;
}
</style>
