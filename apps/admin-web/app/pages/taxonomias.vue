<script setup lang="ts">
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
watch(kind, () => {
  editing.value = null
})
</script>

<template>
  <div>
    <div class="row spread">
      <h1>Gêneros, categorias e tags</h1>
      <button
        class="btn btn-primary"
        @click="edit('new')"
      >
        Novo
      </button>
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
    <StateBlock
      :pending="list.pending.value && !list.data.value"
      :error="list.error.value"
      :empty="!rows.length"
      @retry="list.refresh"
    >
      <div class="table-wrap">
        <table class="table">
          <thead><tr><th>Nome</th><th>Slug</th><th>Descrição</th><th><span class="sr-only">Ações</span></th></tr></thead>
          <tbody>
            <tr
              v-for="t in rows"
              :key="t.id"
              :class="{ deleted: t.deletedAt }"
            >
              <td>
                {{ t.name }}
                <span
                  v-if="t.deletedAt"
                  class="badge danger"
                >excluído</span>
              </td>
              <td><code>{{ t.slug }}</code></td>
              <td class="muted">
                {{ t.description }}
              </td>
              <td class="row">
                <button
                  v-if="!t.deletedAt"
                  class="btn btn-sm"
                  @click="edit(t)"
                >
                  Editar
                </button>
                <button
                  class="btn btn-sm"
                  :class="{ 'btn-danger': !t.deletedAt }"
                  @click="toggle(t)"
                >
                  {{ t.deletedAt ? 'Restaurar' : 'Excluir' }}
                </button>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </StateBlock>
  </div>
</template>

<style scoped>
.grow {
  flex: 1 1 16rem;
}
</style>
