<script setup lang="ts">
import { REPORT_PROBLEM } from '~/graphql/operations'
import type { ReaderChapter } from '~/graphql/types'

/** Tells the team about a problem in the chapter; opens on the current page. */
const open = defineModel<boolean>('open', { default: false })
const props = defineProps<{ chapter: ReaderChapter, currentPage: number }>()

const api = useApi()
const route = useRoute()
const toast = useUiToast()
const { signedIn } = useSession()

const KINDS = [
  { value: 'MISSING_PAGE', label: 'Página faltando' },
  { value: 'WRONG_ORDER', label: 'Páginas fora de ordem' },
  { value: 'UNREADABLE', label: 'Página ilegível ou que não abre' },
  { value: 'OTHER', label: 'Outro problema' },
]
const kind = ref('MISSING_PAGE')
/** 0: the whole chapter */
const page = ref(0)
const details = ref('')
const tried = ref(false)
const sending = ref(false)
const error = ref<unknown>(null)
const detailsError = computed(() => (tried.value && kind.value === 'OTHER' && !details.value.trim() ? 'Conte o que aconteceu.' : null))

watch(open, (v) => {
  if (!v) return
  page.value = props.currentPage
  tried.value = false
  error.value = null
})

async function send() {
  tried.value = true
  if (detailsError.value || sending.value) return
  sending.value = true
  error.value = null
  try {
    await api.request(REPORT_PROBLEM, { i: { chapterId: props.chapter.id, kind: kind.value, pageNumber: page.value || null, details: details.value.trim() } })
    open.value = false
    details.value = ''
    toast.push({ title: 'Relato enviado', description: 'Obrigado! Avisaremos quando for resolvido.', tone: 'ok' })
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
    title="Relatar problema"
    size="sm"
  >
    <p
      v-if="!signedIn"
      class="sign-in"
    >
      Entre na sua conta para relatar um problema e saber quando ele for resolvido.
    </p>
    <form
      v-else
      id="report-form"
      class="report"
      novalidate
      @submit.prevent="send"
    >
      <fieldset>
        <legend>O que aconteceu?</legend>
        <label
          v-for="k in KINDS"
          :key="k.value"
        >
          <input
            v-model="kind"
            type="radio"
            name="problema"
            :value="k.value"
          >
          {{ k.label }}
        </label>
      </fieldset>
      <UiField label="Onde">
        <template #default="{ id }">
          <select
            :id="id"
            v-model.number="page"
            class="input"
          >
            <option :value="0">
              No capítulo todo
            </option>
            <option
              v-for="n in chapter.pages.length"
              :key="n"
              :value="n"
            >
              Página {{ n }}
            </option>
          </select>
        </template>
      </UiField>
      <UiField
        :label="kind === 'OTHER' ? 'Detalhes' : 'Detalhes (opcional)'"
        :error="detailsError"
        :required="kind === 'OTHER'"
      >
        <UiTextarea
          v-model="details"
          rows="3"
          maxlength="500"
        />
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
        v-if="signedIn"
        variant="primary"
        type="submit"
        form="report-form"
        :loading="sending"
      >
        Enviar relato
      </UiButton>
      <UiButton
        v-else
        variant="primary"
        :to="{ path: '/entrar', query: { next: route.fullPath } }"
      >
        Entrar
      </UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.sign-in {
  margin: 0;
}

.report {
  display: grid;
  gap: var(--space-4);
}

.report .field,
.report .field-error {
  margin: 0;
}

fieldset {
  display: grid;
  gap: var(--space-1);
  margin: 0;
  padding: 0;
  border: 0;
}

legend {
  margin-bottom: var(--space-1);
  padding: 0;
  font-size: var(--text-sm);
  font-weight: var(--weight-semibold);
}

fieldset label {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-height: var(--control-h-sm);
}

fieldset input {
  accent-color: var(--accent);
}
</style>
