<script setup lang="ts">
import { ApiError } from '#web-core/graphql'

/** Writes or edits a comment. Plain text only. */
const props = withDefaults(defineProps<{
  label: string
  submitLabel?: string
  /** when editing */
  initial?: { body: string, spoiler: boolean }
  /** opened by a button: takes the focus and can be cancelled */
  inline?: boolean
  send: (body: string, spoiler: boolean) => Promise<void>
}>(), { submitLabel: 'Publicar', initial: undefined })
const emit = defineEmits<{ cancel: [] }>()

const MAX = 1000
const body = ref(props.initial?.body ?? '')
const spoiler = ref(props.initial?.spoiler ?? false)
const error = ref('')
const sending = ref(false)
const form = ref<HTMLFormElement | null>(null)
onMounted(() => {
  if (props.inline) form.value?.querySelector('textarea')?.focus()
})
watch(body, () => {
  error.value = ''
})

async function submit() {
  if (sending.value) return
  if (!body.value.trim()) {
    error.value = 'Escreva alguma coisa.'
    return
  }
  sending.value = true
  try {
    await props.send(body.value, spoiler.value)
    body.value = ''
    spoiler.value = false
  }
  catch (e) {
    const code = e instanceof ApiError ? e.code : ''
    const known: Record<string, string> = { FORBIDDEN: 'Você não pode comentar no momento.', CONFLICT: 'Os comentários foram desligados aqui.', NOT_FOUND: 'Este comentário não está mais disponível.' }
    error.value = known[code] ?? errorMessage(e)
  }
  finally {
    sending.value = false
  }
}
</script>

<template>
  <form
    ref="form"
    class="comment-form"
    novalidate
    @submit.prevent="submit"
  >
    <UiField
      :label="label"
      :error="error || null"
    >
      <UiTextarea
        v-model="body"
        rows="3"
        :maxlength="MAX"
      />
    </UiField>
    <div class="foot">
      <label class="spoiler">
        <input
          v-model="spoiler"
          type="checkbox"
        >
        Contém spoiler
      </label>
      <span
        v-if="body.length > MAX - 200"
        class="left"
      >{{ MAX - body.length }} restantes</span>
      <span class="buttons">
        <UiButton
          v-if="inline"
          variant="ghost"
          size="sm"
          @click="emit('cancel')"
        >
          Cancelar
        </UiButton>
        <UiButton
          variant="primary"
          size="sm"
          type="submit"
          :loading="sending"
        >
          {{ submitLabel }}
        </UiButton>
      </span>
    </div>
  </form>
</template>

<style scoped>
.comment-form {
  display: grid;
  gap: var(--space-2);
}

.comment-form .field {
  margin: 0;
}

.foot {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-2) var(--space-3);
}

.spoiler {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-height: var(--control-h-sm);
  font-size: var(--text-sm);
}

.spoiler input {
  accent-color: var(--accent);
}

.left {
  color: var(--muted);
  font-size: var(--text-xs);
}

.buttons {
  display: flex;
  gap: var(--space-2);
  margin-left: auto;
}
</style>
