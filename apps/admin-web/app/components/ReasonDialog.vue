<script setup lang="ts">
/** Asks for a text and does something with it; closes when it works. */
const props = withDefaults(defineProps<{
  title: string
  label: string
  hint?: string
  confirmLabel: string
  action: (text: string) => Promise<unknown>
}>(), { hint: undefined })
const open = defineModel<boolean>('open', { required: true })
const uid = useId()
const text = ref('')
const busy = ref(false)
const error = ref<unknown>(null)
watch(open, () => {
  text.value = ''
  error.value = null
})
async function send() {
  busy.value = true
  error.value = null
  try {
    await props.action(text.value.trim())
    open.value = false
  }
  catch (e) {
    error.value = e
  }
  busy.value = false
}
</script>

<template>
  <UiDialog
    v-model:open="open"
    :title="title"
    size="sm"
  >
    <form
      :id="`${uid}-form`"
      @submit.prevent="send"
    >
      <UiField
        v-slot="f"
        :label="label"
        :hint="hint"
        :error="error ? errorMessage(error) : null"
      >
        <textarea
          :id="f.id"
          v-model="text"
          class="input"
          rows="4"
          minlength="5"
          maxlength="1000"
          required
          :aria-describedby="f.describedBy"
          :aria-invalid="f.invalid || undefined"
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
        type="submit"
        :form="`${uid}-form`"
        variant="primary"
        :loading="busy"
        :disabled="text.trim().length < 5"
      >
        {{ confirmLabel }}
      </UiButton>
    </template>
  </UiDialog>
</template>
