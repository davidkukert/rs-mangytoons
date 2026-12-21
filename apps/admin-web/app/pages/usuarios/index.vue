<script setup lang="ts">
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
      :pending="list.pending.value"
      :error="list.error.value"
      :empty="!list.rows.value.length"
      empty-text="Nenhum usuário encontrado."
      @retry="list.refresh"
    >
      <p class="muted">
        {{ list.total.value }} conta(s)
      </p>
      <div class="table-wrap">
        <table class="table">
          <thead><tr><th>Usuário</th><th>E-mail</th><th>Cargos</th><th>Situação</th><th>Criada</th><th>Último acesso</th></tr></thead>
          <tbody>
            <tr
              v-for="u in list.rows.value"
              :key="u.id"
            >
              <td>
                <NuxtLink :to="`/usuarios/${u.id}`">{{ u.username }}</NuxtLink>
                <div class="hint">
                  {{ u.displayName }}
                </div>
              </td>
              <td>{{ u.email }}</td>
              <td>{{ u.roles.join(', ') }}</td>
              <td><UserStatusBadge :status="u.status" /></td>
              <td>{{ formatDateTime(u.createdAt) }}</td>
              <td>{{ relativeTime(u.lastLoginAt) || '—' }}</td>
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
