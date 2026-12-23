<script setup lang="ts">
import { BookOpen, Plus } from 'lucide-vue-next'
import { BULK_WORKS, WORKS } from '~/graphql/operations'
import type { BulkResult, Connection, WorkRow } from '~/graphql/types'

useHead({ title: 'Obras — Mangytoons Admin' })
const api = useApi()
const { can } = useSession()
const { confirm } = useConfirm()
const toast = useToast()
const route = useRoute()
const router = useRouter()

const search = ref('')
const pub = ref<string[]>(['DRAFT', 'PUBLISHED', 'ARCHIVED'])
const type = ref('')
// the trash tab is in the URL (?aba=lixeira), so the dashboard can link to it
const trash = computed({
  get: () => route.query.aba === 'lixeira',
  set: (v: boolean) => {
    router.replace({ query: { ...route.query, aba: v ? 'lixeira' : undefined } })
  },
})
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

const density = useTableDensity()
const COLUMNS: UiColumn[] = [
  { key: 'cover', label: 'Capa', hideLabel: true, width: '3.5rem' },
  { key: 'title', label: 'Título', sortable: true },
  { key: 'type', label: 'Tipo' },
  { key: 'status', label: 'Situação' },
  { key: 'publicationStatus', label: 'Publicação' },
  { key: 'chapterCount', label: 'Capítulos', align: 'end' },
  { key: 'updatedAt', label: 'Atualizada', sortable: true, sortDir: 'desc' },
]
// the API sorts in one direction per field: the header just picks the field
const COLUMN_SORT: Record<string, { sort: string, dir: UiSortDir }> = {
  title: { sort: 'TITLE_ASC', dir: 'asc' },
  updatedAt: { sort: 'UPDATED_DESC', dir: 'desc' },
}
const columnSort = computed<UiSort | null>({
  get: () => {
    const hit = Object.entries(COLUMN_SORT).find(([, v]) => v.sort === sort.value)
    return hit ? { key: hit[0], dir: hit[1].dir } : null
  },
  set: (v) => {
    if (v && COLUMN_SORT[v.key]) sort.value = COLUMN_SORT[v.key]!.sort
  },
})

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
    const d = await api.request<{ bulkWorkAction: BulkResult }>(BULK_WORKS, { ids: selected.value, action: a.key }, { timeoutMs: 60_000 })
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
    <div class="page-head">
      <h1>Obras</h1>
      <UiButton
        v-if="can('works.manage')"
        variant="primary"
        to="/obras/nova"
        :icon="Plus"
      >
        Nova obra
      </UiButton>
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

    <StateBlock
      :error="list.error.value && !rows.length ? list.error.value : null"
      @retry="list.refresh"
    >
      <UiDataTable
        v-model:sort="columnSort"
        v-model:selected="selected"
        v-model:density="density"
        :columns="COLUMNS"
        :rows="rows"
        :row-key="w => w.id"
        :row-class="w => (w.deletedAt ? 'deleted' : undefined)"
        :select-label="w => `Selecionar ${w.title}`"
        :loading="list.pending.value"
        :selectable="available.length > 0"
        :label="trash ? 'Obras na lixeira' : 'Obras'"
        :empty-title="trash ? 'A lixeira está vazia.' : 'Nenhuma obra encontrada.'"
        :empty-description="trash ? undefined : 'Mude os filtros ou crie uma obra.'"
        :empty-icon="BookOpen"
      >
        <template #toolbar>
          <span>{{ total }} obra(s)</span>
        </template>
        <template #bulk="{ count, clear }">
          <strong>{{ count }} selecionada(s)</strong>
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
            @click="clear"
          >
            Limpar seleção
          </button>
        </template>
        <template #cell-cover="{ row }">
          <img
            v-if="row.cover"
            class="thumb"
            :src="smallestUrl(row.cover)"
            alt=""
          >
          <span
            v-else
            class="thumb"
          />
        </template>
        <template #cell-title="{ row }">
          <NuxtLink :to="`/obras/${row.id}`">
            {{ row.title }}
          </NuxtLink>
          <div class="cell-sub">
            /{{ row.slug }}
          </div>
          <UiBadge
            v-if="row.synopsisUntranslated"
            tone="warn"
          >
            Falta traduzir a sinopse
          </UiBadge>
        </template>
        <template #cell-type="{ row }">
          {{ WORK_TYPE_LABEL[row.type] }}
        </template>
        <template #cell-status="{ row }">
          {{ WORK_STATUS_LABEL[row.status] }}
        </template>
        <template #cell-publicationStatus="{ row }">
          <PubBadge
            :status="row.publicationStatus"
            :deleted="!!row.deletedAt"
            :off-air="row.offAir"
          />
        </template>
        <template #cell-updatedAt="{ row }">
          {{ relativeTime(row.updatedAt) }}
        </template>
        <template
          v-if="hasMore"
          #footer
        >
          <span>Mostrando {{ rows.length }} de {{ total }}</span>
          <UiButton
            :loading="list.loadingMore.value"
            @click="loadMore"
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

.pubs {
  border: 0;
  padding: 0;
}

.density-compact .thumb {
  width: 28px;
  height: 42px;
}
</style>
