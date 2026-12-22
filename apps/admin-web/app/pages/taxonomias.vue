<script setup lang="ts">
import { Plus, Tags } from 'lucide-vue-next'
import { CREATE_TERM, DELETE_TERM, RESTORE_TERM, TERMS, UPDATE_TERM } from '~/graphql/operations'
import type { Term } from '~/graphql/types'

useHead({ title: 'Taxonomias — Mangytoons Admin' })
const api = useApi()
const toast = useToast()
const { confirm } = useConfirm()

type Kind = 'GENRE' | 'CATEGORY' | 'TAG'
type ListKey = 'genres' | 'categories' | 'tags'
const KINDS: { kind: Kind, key: ListKey, label: string }[] = [
  { kind: 'GENRE', key: 'genres', label: 'Gêneros' },
  { kind: 'CATEGORY', key: 'categories', label: 'Categorias' },
  { kind: 'TAG', key: 'tags', label: 'Tags' },
]
const kind = ref<Kind>('GENRE')
const showDeleted = ref(false)
const search = ref('')
const list = useAsync(() => api.request<Record<ListKey, Term[]>>(TERMS, { deleted: showDeleted.value }), { watch: [showDeleted] })
const rows = computed(() => {
  const key = KINDS.find(k => k.kind === kind.value)!.key
  const all = list.data.value?.[key] ?? []
  const s = search.value.trim().toLowerCase()
  return s ? all.filter(t => t.name.toLowerCase().includes(s) || t.slug.includes(s)) : all
})

const editing = ref<Term | 'new' | null>(null)
const busy = ref(false)
const error = ref<unknown>(null)
function edit(t: Term | 'new') {
  editing.value = t
  error.value = null
}
async function save(input: Record<string, unknown>) {
  busy.value = true
  error.value = null
  try {
    if (editing.value === 'new') await api.request(CREATE_TERM, { k: kind.value, i: input })
    else if (editing.value) await api.request(UPDATE_TERM, { k: kind.value, id: editing.value.id, i: input })
    toast.ok('Salvo.')
    editing.value = null
    await list.refresh()
  }
  catch (e) {
    error.value = e
  }
  finally {
    busy.value = false
  }
}
async function toggle(t: Term) {
  if (!t.deletedAt && !await confirm({ title: `Excluir “${t.name}”?`, message: 'O termo deixa de aparecer nos filtros e nas obras. Ele pode ser restaurado.', confirmLabel: 'Excluir', danger: true })) return
  if (await withFeedback(() => api.request(t.deletedAt ? RESTORE_TERM : DELETE_TERM, { k: kind.value, id: t.id }), t.deletedAt ? 'Restaurado.' : 'Excluído.')) await list.refresh()
}
const editorOpen = computed({
  get: () => editing.value !== null,
  set: (v: boolean) => {
    if (!v) editing.value = null
  },
})
const NEW_TITLE: Record<Kind, string> = { GENRE: 'Novo gênero', CATEGORY: 'Nova categoria', TAG: 'Nova tag' }
const density = useTableDensity()
const COLUMNS: UiColumn[] = [
  { key: 'name', label: 'Nome' },
  { key: 'slug', label: 'Slug' },
  { key: 'description', label: 'Descrição' },
  { key: 'actions', label: 'Ações', hideLabel: true, align: 'end' },
]
watch(kind, () => {
  editing.value = null
})
</script>

<template>
  <div>
    <div class="page-head">
      <h1>Gêneros, categorias e tags</h1>
      <UiButton
        variant="primary"
        :icon="Plus"
        @click="edit('new')"
      >
        Novo
      </UiButton>
    </div>
    <div
      class="tabs"
      role="tablist"
    >
      <button
        v-for="k in KINDS"
        :key="k.kind"
        class="tab"
        role="tab"
        :aria-selected="kind === k.kind"
        @click="kind = k.kind"
      >
        {{ k.label }}
      </button>
    </div>
    <div class="toolbar">
      <div class="field grow">
        <label for="busca">Filtrar</label>
        <input
          id="busca"
          v-model="search"
          class="input"
          type="search"
        >
      </div>
      <label class="row"><input
        v-model="showDeleted"
        type="checkbox"
      > Mostrar excluídos</label>
    </div>
    <UiDialog
      v-model:open="editorOpen"
      :title="editing === 'new' ? NEW_TITLE[kind] : editing ? `Editar “${editing.name}”` : ''"
      size="md"
      persistent
    >
      <NamedEditor
        v-if="editing"
        :key="editing === 'new' ? 'new' : editing.id"
        kind="term"
        :initial="editing === 'new' ? null : editing"
        :busy="busy"
        :error="error"
        @save="save"
        @cancel="editing = null"
      />
    </UiDialog>
    <StateBlock
      :error="list.error.value && !list.data.value ? list.error.value : null"
      @retry="list.refresh"
    >
      <UiDataTable
        v-model:density="density"
        :columns="COLUMNS"
        :rows="rows"
        :row-key="t => t.id"
        :row-class="t => (t.deletedAt ? 'deleted' : undefined)"
        :loading="list.pending.value"
        :label="KINDS.find(k => k.kind === kind)!.label"
        empty-title="Nada por aqui."
        empty-description="Mude o filtro ou crie um novo."
        :empty-icon="Tags"
      >
        <template #toolbar>
          <span>{{ rows.length }} registro(s)</span>
        </template>
        <template #cell-slug="{ row }">
          <code>{{ row.slug }}</code>
        </template>
        <template #cell-description="{ row }">
          <span class="muted">{{ row.description || '—' }}</span>
        </template>
        <template #cell-actions="{ row }">
          <span class="row-actions">
            <UiBadge
              v-if="row.deletedAt"
              tone="danger"
            >
              excluído
            </UiBadge>
            <UiButton
              v-if="!row.deletedAt"
              size="sm"
              variant="ghost"
              @click="edit(row)"
            >
              Editar<span class="sr-only"> {{ row.name }}</span>
            </UiButton>
            <UiButton
              size="sm"
              :variant="row.deletedAt ? 'secondary' : 'danger'"
              @click="toggle(row)"
            >
              {{ row.deletedAt ? 'Restaurar' : 'Excluir' }}<span class="sr-only"> {{ row.name }}</span>
            </UiButton>
          </span>
        </template>
      </UiDataTable>
    </StateBlock>
  </div>
</template>

<style scoped>
.grow {
  flex: 1 1 16rem;
}
</style>
