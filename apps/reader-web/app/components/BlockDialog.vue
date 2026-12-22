<script setup lang="ts">
import { SET_BLOCKED } from '~/graphql/operations'

/** Asks before blocking someone; `person` says how the viewer met them. */
const open = defineModel<boolean>('open', { default: false })
const props = defineProps<{ name: string, person: { profileId: string } | { commentId: string } | { listId: string } }>()
const emit = defineEmits<{ blocked: [] }>()

const api = useApi()
const toast = useUiToast()
const sending = ref(false)
async function block() {
  if (sending.value) return
  sending.value = true
  try {
    await api.request(SET_BLOCKED, { p: props.person, b: true })
    open.value = false
    toast.push({ title: 'Pessoa bloqueada', description: 'Para desfazer, abra seu perfil, em “Pessoas”.', tone: 'ok' })
    emit('blocked')
  }
  catch (e) {
    toast.push({ title: 'Não foi possível bloquear', description: errorMessage(e), tone: 'danger' })
  }
  finally {
    sending.value = false
  }
}
</script>

<template>
  <UiDialog
    v-model:open="open"
    :title="`Bloquear ${name}?`"
    description="A pessoa não poderá abrir seu perfil, seguir você, responder aos seus comentários nem participar das suas listas, e não será avisada. Os comentários dela ficam cobertos para você."
    size="sm"
  >
    <template #footer>
      <UiButton
        variant="ghost"
        @click="open = false"
      >
        Cancelar
      </UiButton>
      <UiButton
        variant="danger"
        :loading="sending"
        @click="block"
      >
        Bloquear
      </UiButton>
    </template>
  </UiDialog>
</template>
