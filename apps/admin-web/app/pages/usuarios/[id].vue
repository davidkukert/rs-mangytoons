<script setup lang="ts">
import { ASSIGN_ROLE, REMOVE_ROLE, REVOKE_USER_SESSIONS, UPDATE_USER_STATUS, USER_DETAIL } from '~/graphql/operations'
import type { UserRow } from '~/graphql/types'

const api = useApi()
const route = useRoute()
const { can, user: me } = useSession()
const { confirm } = useConfirm()
const id = String(route.params.id)

interface Detail {
  user: (UserRow & {
    permissions: string[]
    sessions: { id: string, createdAt: string, lastUsedAt: string, userAgent: string | null, ip: string | null }[]
    securityEvents: { id: string, kind: string, ip: string | null, userAgent: string | null, createdAt: string }[]
  }) | null
  roles: { key: string, name: string }[]
}
const detail = useAsync(() => api.request<Detail>(USER_DETAIL, { id }))
const u = computed(() => detail.data.value?.user ?? null)
const allRoles = computed(() => detail.data.value?.roles ?? [])
const assignable = computed(() => allRoles.value.filter(r => !u.value?.roles.includes(r.key)))
const roleName = (key: string) => allRoles.value.find(r => r.key === key)?.name ?? key
useHead(() => ({ title: `${u.value?.username ?? 'Usuário'} — Mangytoons Admin` }))
const self = computed(() => me.value?.id === id)

const newStatus = ref('')
const reason = ref('')
async function changeStatus() {
  if (!newStatus.value) return
  const label = USER_STATUS_LABEL[newStatus.value]
  const ok = await confirm({
    title: `Alterar situação para “${label}”?`,
    message: newStatus.value === 'ACTIVE' ? 'A conta poderá voltar a entrar.' : 'A conta não poderá entrar e todas as sessões serão encerradas.',
    confirmLabel: 'Alterar',
    danger: newStatus.value !== 'ACTIVE',
  })
  if (!ok) return
  if (await withFeedback(() => api.request(UPDATE_USER_STATUS, { id, s: newStatus.value, r: reason.value.trim() || null }), 'Situação alterada.')) {
    newStatus.value = ''
    reason.value = ''
    await detail.refresh()
  }
}
async function revokeAll() {
  if (!await confirm({ title: 'Encerrar todas as sessões?', message: 'O usuário precisará entrar novamente em todos os dispositivos.', confirmLabel: 'Encerrar', danger: true })) return
  if (await withFeedback(() => api.request(REVOKE_USER_SESSIONS, { id }), 'Sessões encerradas.')) await detail.refresh()
}
const roleToAdd = ref('')
async function addRole() {
  if (!roleToAdd.value) return
  if (!await confirm({ title: `Conceder cargo “${roleName(roleToAdd.value)}”?`, message: 'As permissões do cargo passam a valer imediatamente.', confirmLabel: 'Conceder' })) return
  if (await withFeedback(() => api.request(ASSIGN_ROLE, { id, role: roleToAdd.value }), 'Cargo concedido.')) {
    roleToAdd.value = ''
    await detail.refresh()
  }
}
async function removeRole(role: string) {
  if (!await confirm({ title: `Remover cargo “${roleName(role)}”?`, message: 'As permissões do cargo deixam de valer imediatamente.', confirmLabel: 'Remover', danger: true })) return
  if (await withFeedback(() => api.request(REMOVE_ROLE, { id, role }), 'Cargo removido.')) await detail.refresh()
}
</script>

<template>
  <div>
    <p><NuxtLink to="/usuarios">← Usuários</NuxtLink></p>
    <StateBlock
      :pending="detail.pending.value && !u"
      :error="detail.error.value"
      :empty="!detail.pending.value && !u"
      empty-text="Usuário não encontrado."
      @retry="detail.refresh"
    >
      <template v-if="u">
        <h1>{{ u.displayName }} <span class="muted">@{{ u.username }}</span></h1>
        <p class="row">
          <UserStatusBadge :status="u.status" />
          <span class="muted">{{ u.email }} · criada em {{ formatDateTime(u.createdAt) }} · último acesso {{ relativeTime(u.lastLoginAt) || 'nunca' }}</span>
        </p>

        <div class="grid">
          <section class="card">
            <h2>Cargos</h2>
            <ul class="list">
              <li
                v-for="r in u.roles"
                :key="r"
              >
                <span>{{ roleName(r) }}</span>
                <button
                  v-if="can('roles.manage')"
                  class="btn btn-sm btn-danger"
                  @click="removeRole(r)"
                >
                  Remover
                </button>
              </li>
            </ul>
            <form
              v-if="can('roles.manage') && assignable.length"
              class="row"
              @submit.prevent="addRole"
            >
              <label
                for="novo-cargo"
                class="sr-only"
              >Cargo</label>
              <select
                id="novo-cargo"
                v-model="roleToAdd"
                class="input grow"
              >
                <option value="">
                  Conceder cargo…
                </option>
                <option
                  v-for="r in assignable"
                  :key="r.key"
                  :value="r.key"
                >
                  {{ r.name }}
                </option>
              </select>
              <button
                class="btn"
                :disabled="!roleToAdd"
              >
                Conceder
              </button>
            </form>
            <details>
              <summary>Permissões efetivas ({{ u.permissions.length }})</summary>
              <ul>
                <li
                  v-for="p in u.permissions"
                  :key="p"
                >
                  <code>{{ p }}</code>
                </li>
              </ul>
            </details>
          </section>

          <section
            v-if="can('users.manage')"
            class="card"
          >
            <h2>Situação da conta</h2>
            <p
              v-if="self"
              class="muted"
            >
              Você não pode alterar a própria conta.
            </p>
            <form
              v-else
              @submit.prevent="changeStatus"
            >
              <div class="field">
                <label for="situacao">Nova situação</label>
                <select
                  id="situacao"
                  v-model="newStatus"
                  class="input"
                >
                  <option value="">
                    Selecione…
                  </option>
                  <option
                    v-for="(l, k) in USER_STATUS_LABEL"
                    :key="k"
                    :value="k"
                    :disabled="k === u.status"
                  >
                    {{ l }}
                  </option>
                </select>
              </div>
              <div class="field">
                <label for="motivo">Motivo (registrado na auditoria)</label>
                <input
                  id="motivo"
                  v-model="reason"
                  class="input"
                  maxlength="500"
                >
              </div>
              <button
                class="btn"
                :disabled="!newStatus"
              >
                Alterar situação
              </button>
            </form>
          </section>
        </div>

        <section class="card block">
          <div class="row spread">
            <h2>Sessões ativas ({{ u.sessions.length }})</h2>
            <button
              v-if="u.sessions.length && can('users.manage') && !self"
              class="btn btn-sm btn-danger"
              @click="revokeAll"
            >
              Encerrar todas
            </button>
          </div>
          <div
            v-if="u.sessions.length"
            class="table-wrap"
          >
            <table class="table">
              <thead><tr><th>Criada</th><th>Último uso</th><th>IP</th><th>Navegador</th></tr></thead>
              <tbody>
                <tr
                  v-for="s in u.sessions"
                  :key="s.id"
                >
                  <td>{{ formatDateTime(s.createdAt) }}</td>
                  <td>{{ relativeTime(s.lastUsedAt) }}</td>
                  <td>{{ s.ip ?? '—' }}</td>
                  <td
                    class="ua"
                    :title="s.userAgent ?? ''"
                  >
                    {{ s.userAgent ?? '—' }}
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
        </section>

        <section class="card block">
          <h2>Eventos de segurança recentes</h2>
          <p
            v-if="!u.securityEvents.length"
            class="muted"
          >
            Nenhum evento.
          </p>
          <div
            v-else
            class="table-wrap"
          >
            <table class="table">
              <thead><tr><th>Quando</th><th>Evento</th><th>IP</th></tr></thead>
              <tbody>
                <tr
                  v-for="e in u.securityEvents"
                  :key="e.id"
                >
                  <td>{{ formatDateTime(e.createdAt) }}</td>
                  <td><code>{{ e.kind }}</code></td>
                  <td>{{ e.ip ?? '—' }}</td>
                </tr>
              </tbody>
            </table>
          </div>
        </section>
      </template>
    </StateBlock>
  </div>
</template>

<style scoped>
.grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
  gap: 1rem;
  margin-bottom: 1rem;
}

.grid h2,
.block h2 {
  margin-top: 0;
}

.block {
  margin-bottom: 1rem;
}

.list {
  list-style: none;
  padding: 0;
  margin: 0 0 1rem;
}

.list li {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 0.35rem 0;
  border-bottom: 1px solid var(--border);
}

.grow {
  flex: 1;
}

.ua {
  max-width: 28rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
