<script setup lang="ts">
import { GROUP_SUGGESTIONS, SUGGEST_WORK } from '~/graphql/operations'
import { linkProblem, type WorkSuggestion } from '~/utils/groups'

/** Works the group asked to translate, and asking for another one. */
const props = defineProps<{ groupId: string }>()
const api = useApi()
const list = useAsync(async () => (await api.request<{ group: { suggestions: WorkSuggestion[] } }>(GROUP_SUGGESTIONS, { id: props.groupId })).group.suggestions)
const STATUS = {
  WAITING: { label: 'Esperando resposta', tone: 'neutral' },
  ACCEPTED: { label: 'Aceita', tone: 'ok' },
  REFUSED: { label: 'Não aceita', tone: 'danger' },
} as const

const open = ref(false)
const form = reactive({ title: '', link: '', note: '' })
const busy = ref(false)
const error = ref<unknown>(null)
const badLink = computed(() => linkProblem(form.link))
function start() {
  Object.assign(form, { title: '', link: '', note: '' })
  error.value = null
  open.value = true
}
async function send() {
  if (badLink.value) return
  busy.value = true
  error.value = null
  try {
    await api.request(SUGGEST_WORK, { id: props.groupId, t: form.title, l: form.link, n: form.note })
    open.value = false
    useToast().ok('Sugestão enviada.')
    await list.refresh()
  }
  catch (e) {
    error.value = e
  }
  busy.value = false
}
</script>

<template>
  <section aria-labelledby="h-sugestoes">
    <div class="row spread">
      <h2 id="h-sugestoes">
        Obras sugeridas
      </h2>
      <UiButton @click="start">
        Sugerir obra
      </UiButton>
    </div>
    <p class="muted">
      Quer traduzir uma obra que não está na lista? A equipe do site avalia e cadastra.
    </p>
    <StateBlock
      :pending="list.pending.value && !list.data.value"
      :error="list.data.value ? null : list.error.value"
      @retry="list.refresh"
    >
      <ul v-if="list.data.value?.length">
        <li
          v-for="s in list.data.value"
          :key="s.id"
        >
          <div class="row">
            <strong>{{ s.title }}</strong>
            <UiBadge :tone="STATUS[s.status].tone">
              {{ STATUS[s.status].label }}
            </UiBadge>
          </div>
          <p
            v-if="s.answer"
            class="muted"
          >
            {{ s.answer }}
          </p>
        </li>
      </ul>
    </StateBlock>
    <UiDialog
      v-model:open="open"
      title="Sugerir obra"
      size="sm"
    >
      <form
        id="sugerir-obra"
        @submit.prevent="send"
      >
        <UiField
          v-slot="f"
          label="Título"
        >
          <input
            :id="f.id"
            v-model="form.title"
            class="input"
            maxlength="300"
            required
          >
        </UiField>
        <UiField
          v-slot="f"
          label="Endereço da obra original (opcional)"
          :error="badLink || null"
        >
          <input
            :id="f.id"
            v-model="form.link"
            class="input"
            type="url"
            maxlength="300"
            :aria-describedby="f.describedBy"
            :aria-invalid="f.invalid || undefined"
          >
        </UiField>
        <UiField
          v-slot="f"
          label="Observação (opcional)"
          hint="Conte se o grupo tem autorização e quantos capítulos já existem."
          :error="error ? errorMessage(error) : null"
        >
          <textarea
            :id="f.id"
            v-model="form.note"
            class="input"
            rows="3"
            maxlength="1000"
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
          type="submit"
          form="sugerir-obra"
          variant="primary"
          :loading="busy"
          :disabled="!form.title.trim() || !!badLink"
        >
          Enviar sugestão
        </UiButton>
      </template>
    </UiDialog>
  </section>
</template>

<style scoped>
section,
ul,
form {
  display: grid;
  gap: var(--space-3);
}

h2,
p,
ul {
  margin: 0;
}

ul {
  padding: 0;
  list-style: none;
}

li {
  overflow-wrap: anywhere;
}
</style>
