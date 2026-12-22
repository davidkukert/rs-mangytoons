<script setup lang="ts">
import { Gift } from 'lucide-vue-next'
import { COURTESIES, END_COURTESY, GRANT_COURTESY } from '~/graphql/operations'

interface Courtesy { id: string, username: string, note: string, grantedBy: string | null, startsAt: string, endsAt: string }
const api = useApi()
const { confirm } = useConfirm()
const list = useAsync(async () => (await api.request<{ courtesies: Courtesy[] }>(COURTESIES)).courtesies)
const COLUMNS: UiColumn[] = [
  { key: 'username', label: 'Quem' },
  { key: 'endsAt', label: 'Até' },
  { key: 'note', label: 'Motivo', block: true },
  { key: 'grantedBy', label: 'Dada por' },
  { key: 'actions', label: 'Ações' },
]
const username = ref('')
const days = ref('30')
const note = ref('')
const busy = ref(false)
async function grant() {
  busy.value = true
  if (await withFeedback(() => api.request(GRANT_COURTESY, { u: username.value, d: Number(days.value), n: note.value }), 'Acesso de cortesia dado.')) {
    username.value = ''
    note.value = ''
    await list.refresh()
  }
  busy.value = false
}
async function end(c: Courtesy) {
  const ok = await confirm({ title: `Encerrar a cortesia de ${c.username}?`, message: 'O acesso dado de graça termina agora. Os dias comprados continuam.', confirmLabel: 'Encerrar', danger: true })
  if (ok && await withFeedback(() => api.request(END_COURTESY, { id: c.id }), 'Cortesia encerrada.')) await list.refresh()
}
</script>

<template>
  <div>
    <form
      class="toolbar card"
      @submit.prevent="grant"
    >
      <div class="field grow">
        <label for="cortesia-quem">Nome de usuário ou e-mail</label>
        <input
          id="cortesia-quem"
          v-model="username"
          class="input"
          autocomplete="off"
          required
        >
      </div>
      <div class="field">
        <label for="cortesia-dias">Dias</label>
        <input
          id="cortesia-dias"
          v-model="days"
          class="input small"
          type="number"
          min="1"
          max="400"
          required
        >
      </div>
      <div class="field grow">
        <label for="cortesia-motivo">Motivo (só a equipe vê)</label>
        <input
          id="cortesia-motivo"
          v-model="note"
          class="input"
          maxlength="200"
        >
      </div>
      <UiButton
        type="submit"
        variant="primary"
        :loading="busy"
      >
        Dar acesso
      </UiButton>
    </form>
    <StateBlock
      :error="list.data.value ? null : list.error.value"
      @retry="list.refresh"
    >
      <UiDataTable
        :columns="COLUMNS"
        :rows="list.data.value ?? []"
        :row-key="c => c.id"
        :loading="list.pending.value"
        :density-toggle="false"
        label="Cortesias"
        empty-title="Nenhuma cortesia valendo."
        :empty-icon="Gift"
      >
        <template #cell-endsAt="{ row }">
          {{ formatDateTime(row.endsAt) }}
        </template>
        <template #cell-note="{ row }">
          {{ row.note || '—' }}
        </template>
        <template #cell-grantedBy="{ row }">
          {{ row.grantedBy ?? '—' }}
        </template>
        <template #cell-actions="{ row }">
          <UiButton
            size="sm"
            :aria-label="`Encerrar a cortesia de ${row.username}`"
            @click="end(row)"
          >
            Encerrar
          </UiButton>
        </template>
      </UiDataTable>
    </StateBlock>
  </div>
</template>
