<script setup lang="ts">
import { SET_GROUP_STATUS } from '~/graphql/operations'
import { GROUP_STATUS, type GroupFull, type GroupStatus } from '~/utils/groups'

/** Suspends, closes or reopens a group. */
const props = defineProps<{ group: GroupFull }>()
const emit = defineEmits<{ changed: [group: GroupFull] }>()
const open = defineModel<boolean>('open', { required: true })

const WHAT: Record<GroupStatus, string> = {
  ACTIVE: 'O grupo aparece para os leitores.',
  SUSPENDED: 'O grupo some do site na hora. Os capítulos dele continuam no ar, sem o nome.',
  CLOSED: 'A página e os créditos do grupo continuam no site, mas ele não trabalha mais.',
}
const status = ref<GroupStatus>('ACTIVE')
const note = ref('')
const busy = ref(false)
const error = ref<unknown>(null)
watch(open, () => {
  status.value = props.group.status
  note.value = ''
  error.value = null
}, { immediate: true })

async function save() {
  busy.value = true
  error.value = null
  try {
    const d = await useApi().request<{ setGroupStatus: GroupFull }>(SET_GROUP_STATUS, { id: props.group.id, s: status.value, n: note.value })
    emit('changed', d.setGroupStatus)
    open.value = false
    useToast().ok('Situação do grupo atualizada.')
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
    title="Mudar a situação"
    size="sm"
  >
    <form
      id="situacao-grupo"
      @submit.prevent="save"
    >
      <fieldset>
        <legend class="sr-only">
          Situação
        </legend>
        <label
          v-for="(s, key) in GROUP_STATUS"
          :key="key"
        >
          <input
            v-model="status"
            type="radio"
            name="situacao"
            :value="key"
          >
          <span><strong>{{ s.label }}</strong><br>{{ WHAT[key] }}</span>
        </label>
      </fieldset>
      <UiField
        v-slot="f"
        :label="status === 'SUSPENDED' ? 'Motivo' : 'Motivo (opcional)'"
        hint="Só a equipe do site vê."
        :error="error ? errorMessage(error) : null"
      >
        <textarea
          :id="f.id"
          v-model="note"
          class="input"
          rows="3"
          maxlength="1000"
          :minlength="status === 'SUSPENDED' ? 10 : undefined"
          :required="status === 'SUSPENDED'"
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
        form="situacao-grupo"
        :variant="status === 'SUSPENDED' ? 'danger' : 'primary'"
        :loading="busy"
        :disabled="status === group.status"
      >
        Salvar situação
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
  margin: 0;
  padding: 0;
  border: 0;
}

label {
  display: flex;
  gap: var(--space-2);
  align-items: baseline;
}
</style>
