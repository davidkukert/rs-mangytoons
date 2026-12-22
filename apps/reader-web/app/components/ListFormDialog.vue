<script setup lang="ts">
import { SAVE_LIST } from '~/graphql/operations'
import type { ReadingListTexts } from '~/graphql/types'

/** Creates a list or, with `list`, changes its name and description. */
const open = defineModel<boolean>('open', { default: false })
const props = defineProps<{ list?: ReadingListTexts | null }>()
const emit = defineEmits<{ saved: [list: ReadingListTexts] }>()

const api = useApi()
const uid = useId()
const title = ref('')
const description = ref('')
const tried = ref(false)
const saving = ref(false)
const error = ref<unknown>(null)
const titleError = computed(() => (tried.value && !title.value.trim() ? 'Dê um nome à lista.' : null))

watch(open, (v) => {
  if (!v) return
  title.value = props.list?.title ?? ''
  description.value = props.list?.description ?? ''
  tried.value = false
  error.value = null
})

async function save() {
  tried.value = true
  if (titleError.value || saving.value) return
  saving.value = true
  error.value = null
  try {
    const d = await api.request<{ saveList: ReadingListTexts }>(SAVE_LIST, { id: props.list?.id ?? null, t: title.value, d: description.value })
    open.value = false
    emit('saved', d.saveList)
  }
  catch (e) {
    error.value = listError(e)
  }
  finally {
    saving.value = false
  }
}
</script>

<template>
  <UiDialog
    v-model:open="open"
    :title="list ? 'Editar lista' : 'Nova lista'"
    size="sm"
    persistent
  >
    <form
      :id="`${uid}-form`"
      class="form"
      novalidate
      @submit.prevent="save"
    >
      <UiField
        label="Nome"
        :error="titleError"
        required
      >
        <UiInput
          v-model="title"
          maxlength="80"
          autocomplete="off"
        />
      </UiField>
      <UiField label="Descrição (opcional)">
        <UiTextarea
          v-model="description"
          rows="3"
          maxlength="500"
        />
      </UiField>
      <p
        v-if="error"
        class="field-error"
        role="alert"
      >
        {{ error }}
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
        :loading="saving"
      >
        {{ list ? 'Salvar' : 'Criar lista' }}
      </UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.form {
  display: grid;
  gap: var(--space-4);
}

.form .field,
.form .field-error {
  margin: 0;
}
</style>
