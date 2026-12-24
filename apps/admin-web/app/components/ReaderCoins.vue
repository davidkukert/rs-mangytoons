<script setup lang="ts">
import { Receipt } from 'lucide-vue-next'
import { ADJUST_COINS, READER_COINS } from '~/graphql/operations'
import type { Connection } from '~/graphql/types'

/** The wallet of a person, and giving or taking coins. */
type Kind = 'PURCHASE' | 'REFUND' | 'UNLOCK' | 'UNLOCK_RETURNED' | 'COURTESY' | 'CORRECTION'
interface Entry { id: string, kind: Kind, coins: number, note: string, createdAt: string, item: string | null, displayNumber: string | null, workTitle: string | null, madeBy: string | null }
interface Coins { balance: { total: number, bought: number, given: number }, entries: Connection<Entry> }
const api = useApi()
const search = ref('')
const username = ref('')
const balance = ref<Coins['balance'] | null>(null)
const EMPTY: Connection<Entry> = { nodes: [], totalCount: 0, pageInfo: { hasNextPage: false, endCursor: null } }
const list = usePagedList<Entry>(async (after) => {
  if (!after) balance.value = null
  if (!username.value) return EMPTY
  const { readerCoins: r } = await api.request<{ readerCoins: Coins }>(READER_COINS, { u: username.value, after })
  balance.value = r.balance
  return r.entries
}, [username])

const KIND: Record<Kind, string> = { PURCHASE: 'Compra', REFUND: 'Compra devolvida', UNLOCK: 'Capítulo liberado', UNLOCK_RETURNED: 'Moedas de volta', COURTESY: 'Cortesia', CORRECTION: 'Correção' }
const COLUMNS: UiColumn[] = [
  { key: 'createdAt', label: 'Quando' },
  { key: 'kind', label: 'O que' },
  { key: 'coins', label: 'Moedas' },
  { key: 'about', label: 'Detalhe', block: true },
  { key: 'madeBy', label: 'Por' },
]
const about = (e: Entry) => e.item ?? (e.workTitle ? `${e.workTitle} · Capítulo ${e.displayNumber}` : e.note || '—')

const take = ref('dar')
const amount = ref('')
const note = ref('')
const busy = ref(false)
async function adjust() {
  busy.value = true
  const c = Number(amount.value) * (take.value === 'dar' ? 1 : -1)
  if (await withFeedback(() => api.request(ADJUST_COINS, { u: username.value, c, n: note.value }), c > 0 ? 'Moedas dadas.' : 'Moedas retiradas.')) {
    amount.value = ''
    note.value = ''
    await list.refresh()
  }
  busy.value = false
}
</script>

<template>
  <section
    class="reader"
    aria-labelledby="h-carteira"
  >
    <h2 id="h-carteira">
      Carteira de um leitor
    </h2>
    <form
      class="toolbar"
      @submit.prevent="username = search.trim()"
    >
      <div class="field grow">
        <label for="carteira-quem">Nome de usuário ou e-mail</label>
        <input
          id="carteira-quem"
          v-model="search"
          class="input"
          autocomplete="off"
          required
        >
      </div>
      <UiButton type="submit">
        Ver carteira
      </UiButton>
    </form>
    <StateBlock
      v-if="username"
      :error="balance ? null : list.error.value"
      @retry="list.refresh"
    >
      <template v-if="balance">
        <p>
          <strong>{{ username }}</strong> tem <strong>{{ coins(balance.total) }}</strong>: {{ balance.bought.toLocaleString('pt-BR') }} de compras e {{ balance.given.toLocaleString('pt-BR') }} de cortesia.
        </p>
        <form
          class="toolbar card"
          @submit.prevent="adjust"
        >
          <div class="field">
            <label for="carteira-acao">Ação</label>
            <select
              id="carteira-acao"
              v-model="take"
              class="input"
            >
              <option value="dar">
                Dar
              </option>
              <option value="tirar">
                Retirar
              </option>
            </select>
          </div>
          <div class="field">
            <label for="carteira-moedas">Moedas</label>
            <input
              id="carteira-moedas"
              v-model="amount"
              class="input small"
              type="number"
              min="1"
              max="100000"
              required
            >
          </div>
          <div class="field grow">
            <label for="carteira-motivo">Motivo (o leitor vê)</label>
            <input
              id="carteira-motivo"
              v-model="note"
              class="input"
              maxlength="200"
              required
            >
          </div>
          <UiButton
            type="submit"
            variant="primary"
            :loading="busy"
          >
            Confirmar
          </UiButton>
        </form>
      </template>
      <UiDataTable
        :columns="COLUMNS"
        :rows="list.rows.value"
        :row-key="e => e.id"
        :loading="list.pending.value"
        :density-toggle="false"
        label="Extrato do leitor"
        empty-title="Nenhuma moeda até agora."
        :empty-icon="Receipt"
      >
        <template #cell-createdAt="{ row }">
          {{ formatDateTime(row.createdAt) }}
        </template>
        <template #cell-kind="{ row }">
          {{ KIND[row.kind] }}
        </template>
        <template #cell-coins="{ row }">
          {{ row.coins > 0 ? '+' : '' }}{{ row.coins.toLocaleString('pt-BR') }}
        </template>
        <template #cell-about="{ row }">
          {{ about(row) }}
        </template>
        <template #cell-madeBy="{ row }">
          {{ row.madeBy ?? '—' }}
        </template>
      </UiDataTable>
      <UiButton
        v-if="list.hasMore.value"
        :loading="list.loadingMore.value"
        @click="list.loadMore"
      >
        Carregar mais
      </UiButton>
    </StateBlock>
  </section>
</template>

<style scoped>
.reader {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-3);
}

h2,
p {
  margin: 0;
  overflow-wrap: anywhere;
}
</style>
