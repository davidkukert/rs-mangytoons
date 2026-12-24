<script setup lang="ts">
import { GROUP_DECLARATION, SUBMIT_CHAPTER } from '~/graphql/operations'
import type { ChapterRow } from '~/graphql/types'
import { defaultSchedule, fromLocalInput, scheduleProblem, timeZoneLabel, toLocalInput } from '~/utils/schedule'

/** A group sends chapters, declaring it has authorization. Trusted groups publish at once. */
const props = defineProps<{ chapters: Pick<ChapterRow, 'id' | 'displayNumber' | 'title'>[], trusted: boolean }>()
const emit = defineEmits<{ sent: [] }>()
const open = defineModel<boolean>('open', { required: true })

const api = useApi()
const declaration = useAsync(async () => (await api.request<{ groupDeclaration: string }>(GROUP_DECLARATION)).groupDeclaration, { immediate: false })
const when = ref<'now' | 'date'>('now')
const at = ref('')
const min = ref('')
const authorized = ref(false)
const busy = ref(false)
const error = ref<string | null>(null)
const dateError = ref<string | null>(null)
const many = computed(() => props.chapters.length > 1)
watch(open, (v) => {
  if (!v) return
  when.value = 'now'
  at.value = toLocalInput(defaultSchedule())
  min.value = toLocalInput(new Date())
  authorized.value = false
  error.value = dateError.value = null
  if (!declaration.data.value) void declaration.refresh()
})

async function send() {
  error.value = null
  dateError.value = when.value === 'date' ? scheduleProblem(at.value) : null
  if (dateError.value) return
  busy.value = true
  const date = when.value === 'date' ? fromLocalInput(at.value)!.toISOString() : null
  const list = [...props.chapters]
  let done = 0
  try {
    for (const c of list) {
      await api.request(SUBMIT_CHAPTER, { id: c.id, a: authorized.value, at: date })
      done++
    }
    useToast().ok(props.trusted ? (date ? 'Publicação agendada.' : 'Publicado.') : 'Enviado para revisão.')
    open.value = false
    emit('sent')
  }
  catch (e) {
    error.value = many.value ? `${chapterLabel(list[done]!)}: ${errorMessage(e)} (${done} de ${list.length} enviados)` : errorMessage(e)
    // the ones already sent leave the list
    if (done) emit('sent')
  }
  busy.value = false
}
</script>

<template>
  <UiDialog
    v-model:open="open"
    :title="trusted ? 'Publicar' : 'Enviar para revisão'"
    :description="trusted ? 'O grupo publica sem revisão.' : 'A equipe do site confere e publica, ou devolve dizendo o que ajustar.'"
    size="sm"
  >
    <form
      id="enviar-capitulo"
      novalidate
      @submit.prevent="send"
    >
      <p v-if="many">
        {{ chapters.length }} capítulos: {{ chapters.map(c => c.displayNumber).join(', ') }}
      </p>
      <fieldset>
        <legend>Quando publicar</legend>
        <label>
          <input
            v-model="when"
            type="radio"
            name="quando"
            value="now"
          >
          {{ trusted ? 'Agora' : 'Assim que for aprovado' }}
        </label>
        <label>
          <input
            v-model="when"
            type="radio"
            name="quando"
            value="date"
          >
          Em uma data
        </label>
      </fieldset>
      <UiField
        v-if="when === 'date'"
        label="Data e hora"
        :hint="`Fuso horário: ${timeZoneLabel(fromLocalInput(at) ?? undefined)}`"
        :error="dateError"
        required
      >
        <UiInput
          v-model="at"
          type="datetime-local"
          :min="min"
        />
      </UiField>
      <label class="declare">
        <input
          v-model="authorized"
          type="checkbox"
        >
        <span>{{ declaration.data.value ?? 'Carregando a declaração…' }}</span>
      </label>
      <p class="muted">
        Guardamos quem declarou e quando.
      </p>
      <p
        v-if="error || declaration.error.value"
        class="field-error"
        role="alert"
      >
        {{ error ?? errorMessage(declaration.error.value) }}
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
        type="submit"
        form="enviar-capitulo"
        variant="primary"
        :loading="busy"
        :disabled="!authorized || !declaration.data.value || !chapters.length"
      >
        {{ trusted ? (when === 'date' ? 'Agendar' : 'Publicar agora') : 'Enviar' }}
      </UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
form,
fieldset {
  display: grid;
  gap: var(--space-3);
}

fieldset {
  gap: var(--space-2);
  margin: 0;
  padding: 0;
  border: 0;
}

p {
  margin: 0;
  overflow-wrap: anywhere;
}

label {
  display: flex;
  gap: var(--space-2);
  align-items: baseline;
}

.declare {
  padding: var(--space-3);
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
}
</style>
