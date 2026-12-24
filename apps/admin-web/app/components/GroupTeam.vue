<script setup lang="ts">
import { UserPlus } from 'lucide-vue-next'
import { GROUP_TEAM, INVITE_TO_GROUP, REMOVE_FROM_GROUP, SET_GROUP_ROLE } from '~/graphql/operations'
import type { GroupMember } from '~/utils/groups'

/** The people of a group. Who leads takes care of the members; the team of the site, of the leaders too. */
const props = defineProps<{ groupId: string, leader?: boolean }>()
const api = useApi()
const { user, can } = useSession()
const { confirm } = useConfirm()
const staff = computed(() => can('groups.manage'))
const manages = computed(() => staff.value || props.leader)
const team = useAsync(async () => (await api.request<{ group: { team: GroupMember[] } }>(GROUP_TEAM, { id: props.groupId })).group.team)
const COLUMNS: UiColumn[] = [
  { key: 'displayName', label: 'Pessoa' },
  { key: 'role', label: 'Papel' },
  { key: 'joinedAt', label: 'Situação' },
  { key: 'actions', label: 'Ações', hideLabel: true, align: 'end' },
]

const username = ref('')
const role = ref<'LEADER' | 'MEMBER'>('MEMBER')
const busy = ref(false)
const error = ref<unknown>(null)
async function invite() {
  busy.value = true
  error.value = null
  try {
    team.data.value = (await api.request<{ inviteToGroup: { team: GroupMember[] } }>(INVITE_TO_GROUP, { id: props.groupId, u: username.value.trim(), r: role.value })).inviteToGroup.team
    username.value = ''
    useToast().ok('Convite enviado. A pessoa responde no perfil dela, no site.')
  }
  catch (e) {
    error.value = e
  }
  busy.value = false
}
const removable = (m: GroupMember) => m.userId !== user.value?.id && (staff.value || (props.leader && m.role === 'MEMBER'))
async function remove(m: GroupMember) {
  if (!await confirm(m.joinedAt
    ? { title: `Remover ${m.displayName}?`, message: 'A pessoa perde o acesso ao grupo na hora. Os capítulos que ela enviou continuam.', confirmLabel: 'Remover', danger: true }
    : { title: `Cancelar o convite de ${m.displayName}?`, message: 'O aviso some para a pessoa.', confirmLabel: 'Cancelar convite', danger: true })) return
  if (await withFeedback(() => api.request(REMOVE_FROM_GROUP, { id: props.groupId, u: m.userId }), m.joinedAt ? 'Pessoa removida.' : 'Convite cancelado.')) await team.refresh()
}
async function changeRole(m: GroupMember) {
  const r = m.role === 'LEADER' ? 'MEMBER' : 'LEADER'
  await withFeedback(async () => {
    team.data.value = (await api.request<{ setGroupRole: { team: GroupMember[] } }>(SET_GROUP_ROLE, { id: props.groupId, u: m.userId, r })).setGroupRole.team
  }, 'Papel atualizado.')
}
</script>

<template>
  <section
    class="team"
    aria-labelledby="h-equipe"
  >
    <h2 id="h-equipe">
      Equipe
    </h2>
    <p class="muted">
      O líder cuida das pessoas, da página e dos capítulos, e só entra no painel com a verificação em duas etapas. Membros cuidam dos capítulos.
    </p>
    <form
      v-if="manages"
      class="invite"
      @submit.prevent="invite"
    >
      <UiField
        v-slot="f"
        label="Convidar pelo nome de usuário"
        hint="A pessoa precisa ter conta no site."
        :error="error ? errorMessage(error) : null"
      >
        <input
          :id="f.id"
          v-model="username"
          class="input"
          maxlength="60"
          autocomplete="off"
          autocapitalize="none"
          spellcheck="false"
          required
          :aria-describedby="f.describedBy"
          :aria-invalid="f.invalid || undefined"
        >
      </UiField>
      <div
        v-if="staff"
        class="field"
      >
        <label for="papel">Papel</label>
        <select
          id="papel"
          v-model="role"
          class="input"
        >
          <option value="MEMBER">
            Membro
          </option>
          <option value="LEADER">
            Líder
          </option>
        </select>
      </div>
      <UiButton
        type="submit"
        variant="primary"
        :icon="UserPlus"
        :loading="busy"
        :disabled="!username.trim()"
      >
        Convidar
      </UiButton>
    </form>
    <StateBlock
      :error="team.data.value ? null : team.error.value"
      @retry="team.refresh"
    >
      <UiDataTable
        :columns="COLUMNS"
        :rows="team.data.value ?? []"
        :row-key="m => m.userId"
        :loading="team.pending.value"
        :density-toggle="false"
        label="Equipe do grupo"
        empty-title="Ninguém no grupo ainda."
        empty-description="Convide a primeira pessoa."
      >
        <template #cell-displayName="{ row }">
          {{ row.displayName }} <span class="muted">@{{ row.username }}</span>
        </template>
        <template #cell-role="{ row }">
          {{ row.role === 'LEADER' ? 'Líder' : 'Membro' }}
        </template>
        <template #cell-joinedAt="{ row }">
          <UiBadge :tone="row.joinedAt ? (row.role === 'LEADER' && !row.twoFactor ? 'warn' : 'ok') : 'neutral'">
            {{ !row.joinedAt ? 'Convite enviado' : row.role === 'LEADER' && !row.twoFactor ? 'Falta ligar as duas etapas' : 'No grupo' }}
          </UiBadge>
        </template>
        <template #cell-actions="{ row }">
          <span class="row-actions">
            <UiButton
              v-if="staff"
              size="sm"
              variant="ghost"
              @click="changeRole(row)"
            >
              {{ row.role === 'LEADER' ? 'Tornar membro' : 'Tornar líder' }} <span class="sr-only">{{ row.displayName }}</span>
            </UiButton>
            <UiButton
              v-if="removable(row)"
              size="sm"
              variant="danger"
              @click="remove(row)"
            >
              {{ row.joinedAt ? 'Remover' : 'Cancelar convite' }} <span class="sr-only">{{ row.displayName }}</span>
            </UiButton>
          </span>
        </template>
      </UiDataTable>
    </StateBlock>
  </section>
</template>

<style scoped>
.team {
  display: grid;
  gap: var(--space-3);
}

h2,
.team > p {
  margin: 0;
}

.invite {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
  align-items: start;
}

.invite :deep(.field) {
  margin: 0;
}

.invite > :deep(.btn) {
  margin-top: 1.6rem;
}
</style>
