<script setup lang="ts">
import { Plus } from 'lucide-vue-next'
import { LISTS_FOR_WORK, SAVE_LIST, SET_WORK_IN_LIST } from '~/graphql/operations'

/** Chooses in which of the lists the reader edits the work is; each choice is saved at once. */
const open = defineModel<boolean>('open', { default: false })
const props = defineProps<{ workId: string, title: string }>()

interface Row { id: string, title: string, workCount: number, shared?: boolean }
const api = useApi()
const lists = ref<Row[]>([])
const chosen = ref<string[]>([])
const saving = ref<string[]>([])
const loading = ref(false)
const loadError = ref<unknown>(null)
const error = ref('')
const status = ref('')

async function load() {
  loading.value = true
  loadError.value = null
  try {
    const d = await api.request<{ myLists: Row[], mySharedLists: Row[], myListsWith: string[] }>(LISTS_FOR_WORK, { w: props.workId })
    lists.value = [...d.myLists, ...d.mySharedLists.map(l => ({ ...l, shared: true }))]
    chosen.value = d.myListsWith
  }
  catch (e) {
    loadError.value = e
  }
  finally {
    loading.value = false
  }
}
watch(open, (v) => {
  if (!v) return
  error.value = ''
  status.value = ''
  name.value = ''
  load()
})

async function put(list: Row, present: boolean) {
  const d = await api.request<{ setWorkInList: { workCount: number } }>(SET_WORK_IN_LIST, { l: list.id, w: props.workId, p: present })
  list.workCount = d.setWorkInList.workCount
  chosen.value = present ? [...chosen.value.filter(id => id !== list.id), list.id] : chosen.value.filter(id => id !== list.id)
  status.value = present ? `Adicionada a ${list.title}.` : `Removida de ${list.title}.`
}
async function toggle(list: Row, e: Event) {
  const box = e.target as HTMLInputElement
  const present = box.checked
  error.value = ''
  saving.value.push(list.id)
  try {
    await put(list, present)
  }
  catch (err) {
    box.checked = !present
    error.value = listError(err)
  }
  finally {
    saving.value = saving.value.filter(id => id !== list.id)
  }
}

const name = ref('')
const creating = ref(false)
async function create() {
  if (!name.value.trim() || creating.value) return
  creating.value = true
  error.value = ''
  try {
    const d = await api.request<{ saveList: { id: string, title: string } }>(SAVE_LIST, { id: null, t: name.value, d: '' })
    lists.value.unshift({ id: d.saveList.id, title: d.saveList.title, workCount: 0 })
    name.value = ''
    await put(lists.value[0]!, true)
  }
  catch (e) {
    error.value = listError(e)
  }
  finally {
    creating.value = false
  }
}
</script>

<template>
  <UiDialog
    v-model:open="open"
    title="Adicionar a uma lista"
    :description="title"
    size="sm"
  >
    <StateBlock
      :pending="loading"
      :error="loadError"
      @retry="load"
    >
      <p
        v-if="!lists.length"
        class="hint"
      >
        Você ainda não tem listas. Crie a primeira: ela começa privada.
      </p>
      <ul
        v-else
        class="lists"
        aria-label="Suas listas"
      >
        <li
          v-for="l in lists"
          :key="l.id"
        >
          <label>
            <input
              type="checkbox"
              :checked="chosen.includes(l.id)"
              :disabled="saving.includes(l.id)"
              @change="toggle(l, $event)"
            >
            <span class="name">{{ l.title }}</span>
            <span
              class="count"
              :class="{ below: l.shared }"
            >{{ l.shared ? 'Em grupo · ' : '' }}{{ workCountLabel(l.workCount) }}</span>
          </label>
        </li>
      </ul>
      <form
        class="new"
        @submit.prevent="create"
      >
        <UiField label="Criar uma lista com esta obra">
          <UiInput
            v-model="name"
            maxlength="80"
            autocomplete="off"
            placeholder="Nome da lista"
          />
        </UiField>
        <UiButton
          type="submit"
          :icon="Plus"
          :loading="creating"
          :disabled="!name.trim()"
        >
          Criar
        </UiButton>
      </form>
      <p
        v-if="error"
        class="field-error"
        role="alert"
      >
        {{ error }}
      </p>
      <p
        class="sr-only"
        role="status"
      >
        {{ status }}
      </p>
    </StateBlock>
    <template #footer>
      <UiButton
        variant="primary"
        @click="open = false"
      >
        Pronto
      </UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.hint {
  margin: 0;
}

.lists {
  max-height: 18rem;
  margin: 0;
  padding: 0;
  overflow-y: auto;
  list-style: none;
}

.lists label {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) auto;
  gap: var(--space-3);
  align-items: center;
  min-height: var(--control-h);
  cursor: pointer;
}

.lists input {
  width: 1.125rem;
  height: 1.125rem;
  accent-color: var(--accent);
}

.name {
  overflow-wrap: anywhere;
}

.count {
  color: var(--muted);
  font-size: var(--text-sm);
}

.below {
  grid-column: 2 / -1;
}

.new {
  display: flex;
  gap: var(--space-2);
  align-items: flex-end;
  margin-top: var(--space-4);
}

.new .field {
  flex: 1;
  min-width: 0;
  margin: 0;
}

.field-error {
  margin: var(--space-3) 0 0;
}
</style>
