<script setup lang="ts">
import { SUSPEND_COMMENTER } from '~/graphql/operations'
import type { ModeratedAuthor } from '~/utils/comments'

/** Stops a person from commenting and publishing lists or a profile; open while `author` is set. */
const author = defineModel<ModeratedAuthor | null>('author', { required: true })
const emit = defineEmits<{ done: [] }>()
const api = useApi()
const open = ref(false)
const days = ref('7')
const reason = ref('')
watch(author, (a) => {
  if (!a) return
  days.value = '7'
  reason.value = ''
  open.value = true
})
// the name stays in the title while the dialog fades out
watch(open, (v) => {
  if (!v) setTimeout(() => author.value = null, 300)
})
const suspending = ref(false)
async function suspend() {
  suspending.value = true
  const ok = await withFeedback(() => api.request(SUSPEND_COMMENTER, { u: author.value!.id, d: Number(days.value) || null, r: reason.value }), 'Pessoa suspensa de comentar.')
  suspending.value = false
  if (!ok) return
  open.value = false
  emit('done')
}
</script>

<template>
  <UiDialog
    v-model:open="open"
    :title="`Suspender ${author?.displayName ?? ''} de comentar`"
    size="sm"
  >
    <form
      id="suspender"
      class="suspend"
      @submit.prevent="suspend"
    >
      <p>A pessoa continua lendo e pode apagar o que escreveu, mas não comenta, não edita e não publica listas nem perfil.</p>
      <UiField label="Por quanto tempo">
        <template #default="{ id }">
          <select
            :id="id"
            v-model="days"
            class="input"
          >
            <option value="1">
              1 dia
            </option>
            <option value="7">
              7 dias
            </option>
            <option value="30">
              30 dias
            </option>
            <option value="">
              Até alguém liberar
            </option>
          </select>
        </template>
      </UiField>
      <UiField
        label="Motivo (opcional)"
        hint="Só a equipe vê; fica na auditoria."
      >
        <UiInput
          v-model="reason"
          maxlength="500"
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
        variant="danger"
        type="submit"
        form="suspender"
        :loading="suspending"
      >
        Suspender
      </UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.suspend {
  display: grid;
  gap: var(--space-4);
}

.suspend p,
.suspend .field {
  margin: 0;
}
</style>
