<script setup lang="ts">
import { AUDIT_LOGS } from '~/graphql/operations'
import type { AuditEntry, Connection } from '~/graphql/types'

useHead({ title: 'Auditoria — Mangytoons Admin' })
const api = useApi()
const route = useRoute()

const ENTITY_TYPES = ['work', 'chapter', 'volume', 'genre', 'category', 'tag', 'creator', 'user', 'role']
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
  if (a.entityType === 'user') return `/usuarios/${a.entityId}`
  return null
}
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
      :pending="list.pending.value"
      :error="list.error.value"
      :empty="!list.rows.value.length"
      empty-text="Nenhum registro encontrado."
      @retry="list.refresh"
    >
      <p class="muted">
        {{ list.total.value }} registro(s)
      </p>
      <div class="table-wrap">
        <table class="table">
          <thead><tr><th>Quando</th><th>Quem</th><th>Ação</th><th>Entidade</th><th>Alterações</th></tr></thead>
          <tbody>
            <tr
              v-for="a in list.rows.value"
              :key="a.id"
            >
              <td class="nowrap">
                {{ formatDateTime(a.createdAt) }}
              </td>
              <td>
                <NuxtLink
                  v-if="a.actor"
                  :to="`/usuarios/${a.actor.id}`"
                >
                  {{ a.actor.username }}
                </NuxtLink>
                <span
                  v-else
                  class="muted"
                >sistema</span>
              </td>
              <td><code>{{ a.action }}</code></td>
              <td>
                {{ a.entityType }}
                <NuxtLink
                  v-if="entityLink(a)"
                  :to="entityLink(a)!"
                  class="hint"
                >
                  abrir
                </NuxtLink>
              </td>
              <td><AuditChanges :changes="a.changes" /></td>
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
  flex: 1 1 18rem;
}

.nowrap {
  white-space: nowrap;
}
</style>
