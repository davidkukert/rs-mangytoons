<script setup lang="ts">
import { SCHEDULE_CHAPTER } from '~/graphql/operations'
import type { ChapterRow } from '~/graphql/types'
import { defaultSchedule, fromLocalInput, scheduleProblem, timeZoneLabel, toLocalInput } from '~/utils/schedule'

/** Picks when a draft chapter is published; saves by itself. */
const open = defineModel<boolean>('open', { default: false })
const props = defineProps<{ chapterId: string, scheduledAt: string | null }>()
const emit = defineEmits<{ scheduled: [chapter: ChapterRow] }>()

const api = useApi()
const toast = useToast()
const value = ref('')
const min = ref('')
const error = ref<string | null>(null)
const saving = ref(false)
const zone = computed(() => timeZoneLabel(fromLocalInput(value.value) ?? undefined))

watch(open, (v) => {
  if (!v) return
  value.value = toLocalInput(props.scheduledAt ? new Date(props.scheduledAt) : defaultSchedule())
  min.value = toLocalInput(new Date())
  error.value = null
})

async function save() {
  error.value = scheduleProblem(value.value)
  if (error.value) return
  saving.value = true
  try {
    const at = fromLocalInput(value.value)!.toISOString()
    const d = await api.request<{ scheduleChapter: ChapterRow }>(SCHEDULE_CHAPTER, { id: props.chapterId, at })
    emit('scheduled', d.scheduleChapter)
    toast.ok(`Publicação agendada para ${formatDateTime(d.scheduleChapter.scheduledAt)}.`)
    open.value = false
  }
  catch (e) {
    error.value = errorMessage(e)
  }
  finally {
    saving.value = false
  }
}
</script>

<template>
  <UiDialog
    v-model:open="open"
    title="Agendar publicação"
    description="O capítulo continua como rascunho e é publicado sozinho na data escolhida, em até 1 minuto."
    size="sm"
  >
    <form
      id="schedule-form"
      novalidate
      @submit.prevent="save"
    >
      <UiField
        label="Data e hora"
        :hint="`Fuso horário: ${zone}`"
        :error="error"
        required
      >
        <UiInput
          v-model="value"
          type="datetime-local"
          :min="min"
        />
      </UiField>
    </form>
    <template #footer>
      <UiButton @click="open = false">
        Cancelar
      </UiButton>
      <UiButton
        variant="primary"
        type="submit"
        form="schedule-form"
        :loading="saving"
      >
        {{ scheduledAt ? 'Reagendar' : 'Agendar' }}
      </UiButton>
    </template>
  </UiDialog>
</template>
