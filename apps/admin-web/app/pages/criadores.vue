<script setup lang="ts">
import { PenTool, Plus } from 'lucide-vue-next'
import { CREATE_CREATOR, CREATORS, DELETE_CREATOR, RESTORE_CREATOR, UPDATE_CREATOR } from '~/graphql/operations'
import type { Connection, Creator } from '~/graphql/types'

useHead({ title: 'Autores e artistas — Mangytoons Admin' })
const api = useApi()
const toast = useToast()
const { confirm } = useConfirm()

const search = ref('')
const debounced = useDebounced(search)
const view = ref<'live' | 'all' | 'trash'>('live')
const list = usePagedList<Creator>(async (after) => {
  const d = await api.request<{ creators: Connection<Creator> }>(CREATORS, {
    search: debounced.value || undefined,
    deleted: view.value === 'all',
    only: view.value === 'trash',
    after,
  })
  return d.creators
}, [debounced, view])

const editing = ref<Creator | 'new' | null>(null)
const busy = ref(false)
const error = ref<unknown>(null)
function edit(c: Creator | 'new') {
  editing.value = c
  error.value = null
}
async function save(input: Record<string, unknown>) {
  busy.value = true
  error.value = null
  try {
    if (editing.value === 'new') await api.request(CREATE_CREATOR, { i: input })
    else if (editing.value) await api.request(UPDATE_CREATOR, { id: editing.value.id, i: input })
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
const editorOpen = computed({
  get: () => editing.value !== null,
  set: (v: boolean) => {
    if (!v) editing.value = null
  },
})
const density = useTableDensity()
const COLUMNS: UiColumn[] = [
  { key: 'name', label: 'Nome' },
  { key: 'altNames', label: 'Outros nomes' },
  { key: 'slug', label: 'Slug' },
  { key: 'actions', label: 'Ações', hideLabel: true, align: 'end' },
]
async function toggle(c: Creator) {
  if (!c.deletedAt && !await confirm({ title: `Excluir “${c.name}”?`, message: 'O nome deixa de aparecer nas obras. Pode ser restaurado.', confirmLabel: 'Excluir', danger: true })) return
  if (await withFeedback(() => api.request(c.deletedAt ? RESTORE_CREATOR : DELETE_CREATOR, { id: c.id }), c.deletedAt ? 'Restaurado.' : 'Excluído.')) await list.refresh()
}
</script>

<template>
  <div>
    <div class="page-head">
      <h1>Autores e artistas</h1>
      <UiButton
        variant="primary"
        :icon="Plus"
        @click="edit('new')"
      >
        Novo
      </UiButton>
    </div>
    <div class="toolbar">
      <div class="field grow">
        <label for="busca">Buscar</label>
        <input
          id="busca"
          v-model="search"
          class="input"
          type="search"
        >
      </div>
      <div class="field">
        <label for="visao">Mostrar</label>
        <select
          id="visao"
          v-model="view"
          class="input"
        >
          <option value="live">
            Ativos
          </option>
          <option value="all">
            Todos
          </option>
          <option value="trash">
            Lixeira
          </option>
        </select>
      </div>
    </div>
    <UiDialog
      v-model:open="editorOpen"
      :title="editing === 'new' ? 'Novo autor ou artista' : editing ? `Editar “${editing.name}”` : ''"
      size="md"
      persistent
    >
      <NamedEditor
        v-if="editing"
        :key="editing === 'new' ? 'new' : editing.id"
        kind="creator"
        :initial="editing === 'new' ? null : editing"
        :busy="busy"
        :error="error"
        @save="save"
        @cancel="editing = null"
      />
    </UiDialog>
    <StateBlock
      :error="list.error.value && !list.rows.value.length ? list.error.value : null"
      @retry="list.refresh"
    >
      <UiDataTable
        v-model:density="density"
        :columns="COLUMNS"
        :rows="list.rows.value"
        :row-key="c => c.id"
        :row-class="c => (c.deletedAt ? 'deleted' : undefined)"
        :loading="list.pending.value"
        label="Autores e artistas"
        empty-title="Ninguém encontrado."
        :empty-description="view === 'trash' ? 'A lixeira está vazia.' : 'Mude a busca ou crie um novo.'"
        :empty-icon="PenTool"
      >
        <template #toolbar>
          <span>{{ list.total.value }} registro(s)</span>
        </template>
        <template #cell-altNames="{ row }">
          <span class="muted">{{ row.altNames.join(', ') || '—' }}</span>
        </template>
        <template #cell-slug="{ row }">
          <code>{{ row.slug }}</code>
        </template>
        <template #cell-actions="{ row }">
          <span class="row-actions">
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
        <template
          v-if="list.hasMore.value"
          #footer
        >
          <span>Mostrando {{ list.rows.value.length }} de {{ list.total.value }}</span>
          <UiButton
            :loading="list.loadingMore.value"
            @click="list.loadMore"
          >
            Carregar mais
          </UiButton>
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
