<script setup lang="ts">
import { Plus, UsersRound } from 'lucide-vue-next'
import { GROUPS, SAVE_GROUP } from '~/graphql/operations'
import type { Connection } from '~/graphql/types'
import { GROUP_STATUS, type GroupRow, type GroupStatus } from '~/utils/groups'

useHead({ title: 'Grupos — Mangytoons Admin' })
const api = useApi()
const { counts } = usePendingCounts()
const waiting = computed(() => counts.value['/grupos'] ?? 0)
const search = ref('')
const debounced = useDebounced(search)
const status = ref<GroupStatus>('ACTIVE')
const list = usePagedList<GroupRow>(async after =>
  (await api.request<{ groups: Connection<GroupRow> }>(GROUPS, { q: debounced.value, s: status.value, after })).groups,
[debounced, status])
const density = useTableDensity()
const COLUMNS: UiColumn[] = [
  { key: 'name', label: 'Nome' },
  { key: 'status', label: 'Situação' },
  { key: 'workCount', label: 'Obras', align: 'end' },
  { key: 'chapterCount', label: 'Capítulos', align: 'end' },
]

const creating = ref(false)
const name = ref('')
const busy = ref(false)
const error = ref<unknown>(null)
function open() {
  name.value = ''
  error.value = null
  creating.value = true
}
async function create() {
  busy.value = true
  error.value = null
  try {
    const { saveGroup } = await api.request<{ saveGroup: { id: string } }>(SAVE_GROUP, { i: { name: name.value } })
    creating.value = false
    useToast().ok('Grupo criado.')
    await navigateTo(`/grupos/${saveGroup.id}`)
  }
  catch (e) {
    error.value = e
  }
  busy.value = false
}
</script>

<template>
  <div>
    <div class="page-head">
      <h1>Grupos</h1>
      <UiButton to="/grupos/revisao">
        Revisão{{ waiting ? ` (${waiting})` : '' }}
      </UiButton>
      <UiButton
        variant="primary"
        :icon="Plus"
        @click="open"
      >
        Novo grupo
      </UiButton>
    </div>
    <p class="muted">
      Quem traduz os capítulos. Para creditar os que já existem, abra a obra em “Volumes e capítulos”.
    </p>
    <div class="toolbar">
      <div class="field grow">
        <label for="busca">Buscar</label>
        <input
          id="busca"
          v-model="search"
          class="input"
          type="search"
          maxlength="80"
        >
      </div>
      <div class="field">
        <label for="situacao">Situação</label>
        <select
          id="situacao"
          v-model="status"
          class="input"
        >
          <option
            v-for="(s, key) in GROUP_STATUS"
            :key="key"
            :value="key"
          >
            {{ s.label }}
          </option>
        </select>
      </div>
    </div>
    <StateBlock
      :error="list.error.value && !list.rows.value.length ? list.error.value : null"
      @retry="list.refresh"
    >
      <UiDataTable
        v-model:density="density"
        :columns="COLUMNS"
        :rows="list.rows.value"
        :row-key="g => g.id"
        :loading="list.pending.value"
        label="Grupos"
        empty-title="Nenhum grupo aqui."
        empty-description="Mude a busca ou a situação, ou crie um novo."
        :empty-icon="UsersRound"
      >
        <template #toolbar>
          <span>{{ list.total.value }} grupo(s)</span>
        </template>
        <template #cell-name="{ row }">
          <NuxtLink :to="`/grupos/${row.id}`">
            {{ row.name }}
          </NuxtLink>
        </template>
        <template #cell-status="{ row }">
          <UiBadge :tone="GROUP_STATUS[row.status].tone">
            {{ GROUP_STATUS[row.status].label }}
          </UiBadge>
        </template>
      </UiDataTable>
      <div
        v-if="list.hasMore.value"
        class="row"
      >
        <UiButton
          :loading="list.loadingMore.value"
          @click="list.loadMore"
        >
          Carregar mais
        </UiButton>
      </div>
    </StateBlock>

    <UiDialog
      v-model:open="creating"
      title="Novo grupo"
      size="sm"
    >
      <form
        id="novo-grupo"
        @submit.prevent="create"
      >
        <UiField
          v-slot="f"
          label="Nome do grupo"
          hint="O resto você preenche na página dele."
          :error="error ? errorMessage(error) : null"
        >
          <input
            :id="f.id"
            v-model="name"
            class="input"
            minlength="2"
            maxlength="80"
            required
            :aria-describedby="f.describedBy"
            :aria-invalid="f.invalid || undefined"
          >
        </UiField>
      </form>
      <template #footer>
        <UiButton
          variant="ghost"
          @click="creating = false"
        >
          Cancelar
        </UiButton>
        <UiButton
          type="submit"
          form="novo-grupo"
          variant="primary"
          :loading="busy"
        >
          Criar grupo
        </UiButton>
      </template>
    </UiDialog>
  </div>
</template>

<style scoped>
.grow {
  flex: 1 1 14rem;
}
</style>
