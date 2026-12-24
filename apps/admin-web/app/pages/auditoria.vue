<script setup lang="ts">
import { ScrollText } from 'lucide-vue-next'
import { AUDIT_LOGS } from '~/graphql/operations'
import type { AuditEntry, Connection } from '~/graphql/types'

useHead({ title: 'Auditoria — Mangytoons Admin' })
const api = useApi()
const route = useRoute()

const ENTITY_TYPES = ['work', 'chapter', 'volume', 'genre', 'category', 'tag', 'creator', 'collection', 'announcement', 'showcase', 'ad', 'user', 'role', 'delivery', 'billing', 'plan', 'order', 'copyright_claim', 'group']
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i
const entityType = ref(typeof route.query.entidade === 'string' ? route.query.entidade : '')
const action = ref('')
const entityId = ref(typeof route.query.id === 'string' ? route.query.id : '')
const debouncedAction = useDebounced(action)
const debouncedId = useDebounced(entityId)

const filter = computed(() => ({
  entityType: entityType.value || undefined,
  action: debouncedAction.value || undefined,
  entityId: UUID.test(debouncedId.value) ? debouncedId.value : undefined,
}))
const list = usePagedList<AuditEntry>(async (after) => {
  const d = await api.request<{ auditLogs: Connection<AuditEntry> }>(AUDIT_LOGS, { filter: filter.value, after })
  return d.auditLogs
}, [filter])

function entityLink(a: AuditEntry): string | null {
  if (!a.entityId) return null
  if (a.entityType === 'work') return `/obras/${a.entityId}`
  if (a.entityType === 'group') return `/grupos/${a.entityId}`
  if (a.entityType === 'user') return `/usuarios/${a.entityId}`
  return null
}

const density = useTableDensity()
const COLUMNS: UiColumn[] = [
  { key: 'createdAt', label: 'Quando' },
  { key: 'actor', label: 'Quem' },
  { key: 'action', label: 'Ação' },
  { key: 'entityType', label: 'Entidade' },
  { key: 'changes', label: 'Alterações', block: true },
]
</script>

<template>
  <div>
    <h1>Auditoria</h1>
    <div class="toolbar">
      <div class="field">
        <label for="entidade">Entidade</label>
        <select
          id="entidade"
          v-model="entityType"
          class="input"
        >
          <option value="">
            Todas
          </option>
          <option
            v-for="t in ENTITY_TYPES"
            :key="t"
            :value="t"
          >
            {{ t }}
          </option>
        </select>
      </div>
      <div class="field">
        <label for="acao">Ação</label>
        <input
          id="acao"
          v-model="action"
          class="input"
          placeholder="ex.: work.published"
        >
      </div>
      <div class="field grow">
        <label for="id">ID da entidade</label>
        <input
          id="id"
          v-model="entityId"
          class="input"
          placeholder="UUID"
          :aria-invalid="!!entityId && !UUID.test(entityId.trim())"
        >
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
        :row-key="a => a.id"
        :loading="list.pending.value"
        label="Registros de auditoria"
        empty-title="Nenhum registro encontrado."
        empty-description="Mude os filtros."
        :empty-icon="ScrollText"
      >
        <template #toolbar>
          <span>{{ list.total.value }} registro(s)</span>
        </template>
        <template #cell-createdAt="{ row }">
          <span class="nowrap">{{ formatDateTime(row.createdAt) }}</span>
        </template>
        <template #cell-actor="{ row }">
          <NuxtLink
            v-if="row.actor"
            :to="`/usuarios/${row.actor.id}`"
          >
            {{ row.actor.username }}
          </NuxtLink>
          <span
            v-else
            class="muted"
          >sistema</span>
        </template>
        <template #cell-action="{ row }">
          <code>{{ row.action }}</code>
        </template>
        <template #cell-entityType="{ row }">
          {{ row.entityType }}
          <NuxtLink
            v-if="entityLink(row)"
            :to="entityLink(row)!"
            class="cell-sub"
          >
            abrir<span class="sr-only"> {{ row.entityType }}</span>
          </NuxtLink>
        </template>
        <template #cell-changes="{ row }">
          <AuditChanges :changes="row.changes" />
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
  flex: 1 1 18rem;
}

.nowrap {
  white-space: nowrap;
}
</style>
