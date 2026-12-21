<script setup lang="ts">
import { Users } from 'lucide-vue-next'
import { USERS } from '~/graphql/operations'
import type { Connection, UserRow } from '~/graphql/types'

useHead({ title: 'Usuários — Mangytoons Admin' })
const api = useApi()
const search = ref('')
const debounced = useDebounced(search)
const status = ref('')
const role = ref('')
const roles = ref<{ key: string, name: string }[]>([])

const filter = computed(() => ({ search: debounced.value || undefined, status: status.value || undefined, role: role.value || undefined }))
const list = usePagedList<UserRow>(async (after) => {
  const d = await api.request<{ users: Connection<UserRow>, roles: { key: string, name: string }[] }>(USERS, { filter: filter.value, after })
  roles.value = d.roles
  return d.users
}, [filter])

const density = useTableDensity()
const COLUMNS: UiColumn[] = [
  { key: 'username', label: 'Usuário' },
  { key: 'email', label: 'E-mail' },
  { key: 'roles', label: 'Cargos' },
  { key: 'status', label: 'Situação' },
  { key: 'createdAt', label: 'Criada' },
  { key: 'lastLoginAt', label: 'Último acesso' },
]
const roleName = (key: string) => roles.value.find(r => r.key === key)?.name ?? ROLE_LABEL[key] ?? key
</script>

<template>
  <div>
    <h1>Usuários</h1>
    <div class="toolbar">
      <div class="field grow">
        <label for="busca">Buscar</label>
        <input
          id="busca"
          v-model="search"
          class="input"
          type="search"
          placeholder="E-mail, usuário ou nome"
        >
      </div>
      <div class="field">
        <label for="situacao">Situação</label>
        <select
          id="situacao"
          v-model="status"
          class="input"
        >
          <option value="">
            Todas
          </option>
          <option
            v-for="(l, k) in USER_STATUS_LABEL"
            :key="k"
            :value="k"
          >
            {{ l }}
          </option>
        </select>
      </div>
      <div class="field">
        <label for="cargo">Cargo</label>
        <select
          id="cargo"
          v-model="role"
          class="input"
        >
          <option value="">
            Todos
          </option>
          <option
            v-for="r in roles"
            :key="r.key"
            :value="r.key"
          >
            {{ r.name }}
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
        :row-key="u => u.id"
        :loading="list.pending.value"
        label="Usuários"
        empty-title="Nenhum usuário encontrado."
        empty-description="Mude a busca ou os filtros."
        :empty-icon="Users"
      >
        <template #toolbar>
          <span>{{ list.total.value }} conta(s)</span>
        </template>
        <template #cell-username="{ row }">
          <NuxtLink :to="`/usuarios/${row.id}`">
            {{ row.username }}
          </NuxtLink>
          <div class="cell-sub">
            {{ row.displayName }}
          </div>
        </template>
        <template #cell-roles="{ row }">
          {{ row.roles.map(roleName).join(', ') }}
        </template>
        <template #cell-status="{ row }">
          <UserStatusBadge :status="row.status" />
        </template>
        <template #cell-createdAt="{ row }">
          {{ formatDateTime(row.createdAt) }}
        </template>
        <template #cell-lastLoginAt="{ row }">
          {{ relativeTime(row.lastLoginAt) || '—' }}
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
