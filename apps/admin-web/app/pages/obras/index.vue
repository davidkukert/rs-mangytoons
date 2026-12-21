<script setup lang="ts">
import { BULK_WORKS, WORKS } from '~/graphql/operations'
import type { BulkResult, Connection, WorkRow } from '~/graphql/types'

useHead({ title: 'Obras — Mangytoons Admin' })
const api = useApi()
const { can } = useSession()
const { confirm } = useConfirm()
const toast = useToast()

const search = ref('')
const pub = ref<string[]>(['DRAFT', 'PUBLISHED', 'ARCHIVED'])
const type = ref('')
const trash = ref(false)
const sort = ref('UPDATED_DESC')
const debounced = useDebounced(search)
const selected = ref<string[]>([])

const filter = computed(() => ({
  search: debounced.value || undefined,
  publicationStatuses: pub.value.length ? pub.value : ['DRAFT', 'PUBLISHED', 'ARCHIVED'],
  types: type.value ? [type.value] : undefined,
  onlyDeleted: trash.value || undefined,
}))
const list = usePagedList<WorkRow>(async (after) => {
  const d = await api.request<{ works: Connection<WorkRow> }>(WORKS, { filter: filter.value, sort: sort.value, after })
  if (!after) selected.value = []
  return d.works
}, [filter, sort])
const rows = list.rows
const total = list.total
const hasMore = list.hasMore
const loadMore = list.loadMore

const allSelected = computed(() => rows.value.length > 0 && selected.value.length === rows.value.length)
function toggleAll() {
  selected.value = allSelected.value ? [] : rows.value.map(r => r.id)
}

type Action = 'PUBLISH' | 'UNPUBLISH' | 'ARCHIVE' | 'DELETE' | 'RESTORE'
const ACTIONS: { key: Action, label: string, perm: string, danger?: boolean, trash: boolean }[] = [
  { key: 'PUBLISH', label: 'Publicar', perm: 'works.publish', trash: false },
  { key: 'UNPUBLISH', label: 'Despublicar', perm: 'works.publish', trash: false },
  { key: 'ARCHIVE', label: 'Arquivar', perm: 'works.manage', trash: false },
  { key: 'DELETE', label: 'Mover para a lixeira', perm: 'works.manage', danger: true, trash: false },
  { key: 'RESTORE', label: 'Restaurar', perm: 'works.manage', trash: true },
]
const available = computed(() => ACTIONS.filter(a => a.trash === trash.value && can(a.perm)))

async function bulk(a: (typeof ACTIONS)[number]) {
  const n = selected.value.length
  const ok = await confirm({
    title: `${a.label} ${n} ${n === 1 ? 'obra' : 'obras'}?`,
    message: a.key === 'DELETE' ? 'As obras irão para a lixeira e deixarão de aparecer para os leitores. Elas podem ser restauradas depois.' : 'A ação será registrada na auditoria.',
    confirmLabel: a.label,
    danger: a.danger,
  })
  if (!ok) return
  try {
    const d = await api.request<{ bulkWorkAction: BulkResult }>(BULK_WORKS, { ids: selected.value, action: a.key })
    const r = d.bulkWorkAction
    if (r.succeeded.length) toast.ok(`${a.label}: ${r.succeeded.length} concluída(s).`)
    for (const f of r.failed) {
      const title = rows.value.find(w => w.id === f.id)?.title ?? f.id
      toast.error(new Error(`${title}: ${f.message}`))
    }
    await list.refresh()
  }
  catch (e) {
    toast.error(e)
  }
}
</script>

<template>
  <div>
    <div class="row spread">
      <h1>Obras</h1>
      <NuxtLink
        v-if="can('works.manage')"
        class="btn btn-primary"
        to="/obras/nova"
      >
        Nova obra
      </NuxtLink>
    </div>

    <div
      class="tabs"
      role="tablist"
    >
      <button
        class="tab"
        role="tab"
        :aria-selected="!trash"
        @click="trash = false"
      >
        Catálogo
      </button>
      <button
        class="tab"
        role="tab"
        :aria-selected="trash"
        @click="trash = true"
      >
        Lixeira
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
          placeholder="Título ou título alternativo"
        >
      </div>
      <div class="field">
        <label for="tipo">Tipo</label>
        <select
          id="tipo"
          v-model="type"
          class="input"
        >
          <option value="">
            Todos
          </option>
          <option
            v-for="(l, k) in WORK_TYPE_LABEL"
            :key="k"
            :value="k"
          >
            {{ l }}
          </option>
        </select>
      </div>
      <fieldset class="field pubs">
        <legend class="label">
          Publicação
        </legend>
        <div class="row">
          <label
            v-for="(l, k) in PUBLICATION_LABEL"
            :key="k"
          ><input
            v-model="pub"
            type="checkbox"
            :value="k"
          > {{ l }}</label>
        </div>
      </fieldset>
      <div class="field">
        <label for="ordem">Ordem</label>
        <select
          id="ordem"
          v-model="sort"
          class="input"
        >
          <option value="UPDATED_DESC">
            Atualização
          </option>
          <option value="CREATED_DESC">
            Criação
          </option>
          <option value="TITLE_ASC">
            Título
          </option>
          <option value="POPULAR">
            Popularidade
          </option>
        </select>
      </div>
    </div>

    <div
      v-if="selected.length"
      class="card row bulkbar"
      role="region"
      aria-label="Ações em massa"
    >
      <strong>{{ selected.length }} selecionada(s)</strong>
      <button
        v-for="a in available"
        :key="a.key"
        class="btn btn-sm"
        :class="{ 'btn-danger': a.danger }"
        @click="bulk(a)"
      >
        {{ a.label }}
      </button>
      <button
        class="btn btn-sm btn-link"
        @click="selected = []"
      >
        Limpar seleção
      </button>
    </div>

    <StateBlock
      :pending="list.pending.value"
      :error="list.error.value"
      :empty="!rows.length"
      :empty-text="trash ? 'A lixeira está vazia.' : 'Nenhuma obra encontrada.'"
      @retry="list.refresh"
    >
      <p class="muted">
        {{ total }} obra(s)
      </p>
      <div class="table-wrap">
        <table class="table">
          <thead>
            <tr>
              <th>
                <input
                  type="checkbox"
                  :checked="allSelected"
                  aria-label="Selecionar todas"
                  @change="toggleAll"
                >
              </th>
              <th />
              <th>Título</th>
              <th>Tipo</th>
              <th>Situação</th>
              <th>Publicação</th>
              <th>Capítulos</th>
              <th>Atualizada</th>
            </tr>
          </thead>
          <tbody>
            <tr
              v-for="w in rows"
              :key="w.id"
              :class="{ deleted: w.deletedAt }"
            >
              <td>
                <input
                  v-model="selected"
                  type="checkbox"
                  :value="w.id"
                  :aria-label="`Selecionar ${w.title}`"
                >
              </td>
              <td>
                <img
                  v-if="w.cover"
                  class="thumb"
                  :src="w.cover.url"
                  alt=""
                  loading="lazy"
                >
                <span
                  v-else
                  class="thumb"
                />
              </td>
              <td>
                <NuxtLink :to="`/obras/${w.id}`">{{ w.title }}</NuxtLink>
                <div class="hint">
                  /{{ w.slug }}
                </div>
              </td>
              <td>{{ WORK_TYPE_LABEL[w.type] }}</td>
              <td>{{ WORK_STATUS_LABEL[w.status] }}</td>
              <td>
                <PubBadge
                  :status="w.publicationStatus"
                  :deleted="!!w.deletedAt"
                />
              </td>
              <td>{{ w.chapterCount }}</td>
              <td>{{ relativeTime(w.updatedAt) }}</td>
            </tr>
          </tbody>
        </table>
      </div>
      <div class="more">
        <button
          v-if="hasMore"
          class="btn"
          @click="loadMore"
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

.pubs {
  border: 0;
  padding: 0;
}

.bulkbar {
  margin-bottom: 1rem;
  position: sticky;
  top: 0.5rem;
  z-index: var(--z-sticky);
}
</style>
