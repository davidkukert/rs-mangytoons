<script setup lang="ts">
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
async function toggle(c: Creator) {
  if (!c.deletedAt && !await confirm({ title: `Excluir “${c.name}”?`, message: 'O nome deixa de aparecer nas obras. Pode ser restaurado.', confirmLabel: 'Excluir', danger: true })) return
  if (await withFeedback(() => api.request(c.deletedAt ? RESTORE_CREATOR : DELETE_CREATOR, { id: c.id }), c.deletedAt ? 'Restaurado.' : 'Excluído.')) await list.refresh()
}
</script>

<template>
  <div>
    <div class="row spread">
      <h1>Autores e artistas</h1>
      <button
        class="btn btn-primary"
        @click="edit('new')"
      >
        Novo
      </button>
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
    <StateBlock
      :pending="list.pending.value"
      :error="list.error.value"
      :empty="!list.rows.value.length"
      @retry="list.refresh"
    >
      <p class="muted">
        {{ list.total.value }} registro(s)
      </p>
      <div class="table-wrap">
        <table class="table">
          <thead><tr><th>Nome</th><th>Outros nomes</th><th>Slug</th><th><span class="sr-only">Ações</span></th></tr></thead>
          <tbody>
            <tr
              v-for="c in list.rows.value"
              :key="c.id"
              :class="{ deleted: c.deletedAt }"
            >
              <td>{{ c.name }}</td>
              <td class="muted">
                {{ c.altNames.join(', ') }}
              </td>
              <td><code>{{ c.slug }}</code></td>
              <td class="row">
                <button
                  v-if="!c.deletedAt"
                  class="btn btn-sm"
                  @click="edit(c)"
                >
                  Editar
                </button>
                <button
                  class="btn btn-sm"
                  :class="{ 'btn-danger': !c.deletedAt }"
                  @click="toggle(c)"
                >
                  {{ c.deletedAt ? 'Restaurar' : 'Excluir' }}
                </button>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <div class="more">
        <button
          v-if="list.hasMore.value"
          class="btn"
          :disabled="list.loadingMore.value"
          @click="list.loadMore"
        >
          Carregar mais
        </button>
      </div>
    </StateBlock>
  </div>
</template>

<style scoped>
.grow {
  flex: 1 1 16rem;
}
</style>
