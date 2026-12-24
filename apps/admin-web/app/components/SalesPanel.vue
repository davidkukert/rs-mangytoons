<script setup lang="ts">
import { Receipt } from 'lucide-vue-next'
import { BILLING, REFUND_ORDER, SALES } from '~/graphql/operations'
import type { Connection } from '~/graphql/types'

interface Totals { subscribers: number, courtesies: number, renewing: number, sales: number, receivedCents: number, refundedCents: number, refunding: number, coins: number, coinsUsed: number }
type Status = 'PAID' | 'REFUNDING' | 'REFUNDED'
interface Sale {
  username: string | null
  payment: string | null
  refundReason: string | null
  order: { id: string, planName: string, priceCents: number, status: Status, isRenewal: boolean, paidAt: string }
}

const api = useApi()
const billing = useAsync(() => api.request<{ billingTotals: Totals, offer: { open: boolean, test: boolean } }>(BILLING))
const status = ref('')
const search = ref('')
const query = ref('')
const list = usePagedList<Sale>(async after => (await api.request<{ sales: Connection<Sale> }>(SALES, { s: status.value || null, q: query.value, after })).sales, [status, query])

const cards = computed(() => {
  const t = billing.data.value?.billingTotals
  return t && [
    { label: 'Assinantes agora', value: String(t.subscribers), note: `${t.courtesies} por cortesia, ${t.renewing} com renovação` },
    { label: 'Vendas em 30 dias', value: String(t.sales), note: `${money(t.receivedCents)} recebidos` },
    { label: 'Devolvido em 30 dias', value: money(t.refundedCents), note: t.refunding ? `${t.refunding} a caminho` : 'Nada pendente' },
    { label: 'Moedas usadas em 30 dias', value: t.coinsUsed.toLocaleString('pt-BR'), note: `${t.coins.toLocaleString('pt-BR')} ainda nas carteiras` },
  ]
})
const STATUS: Record<Status, string> = { PAID: 'Paga', REFUNDING: 'Devolvendo', REFUNDED: 'Devolvida' }
const COLUMNS: UiColumn[] = [
  { key: 'paidAt', label: 'Quando' },
  { key: 'username', label: 'Quem' },
  { key: 'plan', label: 'O que' },
  { key: 'price', label: 'Valor' },
  { key: 'status', label: 'Situação', block: true },
  { key: 'actions', label: 'Ações' },
]

const refunding = ref<Sale | null>(null)
const reason = ref('')
const busy = ref(false)
const open = computed({
  get: () => !!refunding.value,
  set: (v) => {
    if (!v) refunding.value = null
  },
})
function ask(s: Sale) {
  reason.value = ''
  refunding.value = s
}
async function refund() {
  busy.value = true
  const ok = await withFeedback(() => api.request(REFUND_ORDER, { id: refunding.value!.order.id, r: reason.value }), 'Devolução pedida.')
  busy.value = false
  if (!ok) return
  refunding.value = null
  await Promise.all([billing.refresh(), list.refresh()])
}
</script>

<template>
  <div class="panel">
    <StateBlock
      :pending="billing.pending.value && !billing.data.value"
      :error="billing.data.value ? null : billing.error.value"
      @retry="billing.refresh"
    >
      <p
        v-if="!billing.data.value?.offer.open"
        class="note"
      >
        Nada está à venda. Crie um plano ou um pacote de moedas e ligue as vendas em “Configuração”.
      </p>
      <p
        v-else-if="billing.data.value.offer.test"
        class="note"
      >
        Modo de teste: os pagamentos são simulados.
      </p>
      <dl class="cards">
        <div
          v-for="c in cards"
          :key="c.label"
          class="card"
        >
          <dt>{{ c.label }}</dt>
          <dd class="value">
            {{ c.value }}
          </dd>
          <dd class="muted">
            {{ c.note }}
          </dd>
        </div>
      </dl>
    </StateBlock>
    <form
      class="toolbar"
      @submit.prevent="query = search"
    >
      <div class="field grow">
        <label for="venda-busca">Nome de usuário ou número do pagamento</label>
        <input
          id="venda-busca"
          v-model="search"
          class="input"
          type="search"
          maxlength="100"
        >
      </div>
      <div class="field">
        <label for="venda-situacao">Situação</label>
        <select
          id="venda-situacao"
          v-model="status"
          class="input"
        >
          <option value="">
            Todas
          </option>
          <option
            v-for="(label, value) in STATUS"
            :key="value"
            :value="value"
          >
            {{ label }}
          </option>
        </select>
      </div>
      <UiButton type="submit">
        Buscar
      </UiButton>
    </form>
    <StateBlock
      :error="list.error.value && !list.rows.value.length ? list.error.value : null"
      @retry="list.refresh"
    >
      <UiDataTable
        :columns="COLUMNS"
        :rows="list.rows.value"
        :row-key="s => s.order.id"
        :loading="list.pending.value"
        :density-toggle="false"
        label="Vendas"
        empty-title="Nenhuma venda."
        :empty-icon="Receipt"
      >
        <template #cell-paidAt="{ row }">
          {{ formatDateTime(row.order.paidAt) }}
        </template>
        <template #cell-username="{ row }">
          {{ row.username ?? 'Conta excluída' }}
        </template>
        <template #cell-plan="{ row }">
          {{ row.order.planName }}{{ row.order.isRenewal ? ' (renovação)' : '' }}
        </template>
        <template #cell-price="{ row }">
          {{ money(row.order.priceCents) }}
        </template>
        <template #cell-status="{ row }">
          {{ STATUS[row.order.status as Status] }}
          <span
            v-if="row.refundReason"
            class="muted"
          >· {{ row.refundReason }}</span>
          <span class="muted pay">Pagamento {{ row.payment }}</span>
        </template>
        <template #cell-actions="{ row }">
          <UiButton
            v-if="row.order.status === 'PAID'"
            size="sm"
            :aria-label="`Devolver o pagamento de ${row.username ?? 'conta excluída'}`"
            @click="ask(row)"
          >
            Devolver
          </UiButton>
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
    <UiDialog
      v-model:open="open"
      title="Devolver o pagamento?"
      size="sm"
    >
      <form
        id="devolver"
        @submit.prevent="refund"
      >
        <p v-if="refunding">
          {{ money(refunding.order.priceCents) }} voltam para {{ refunding.username ?? 'quem pagou' }}, e o acesso desta compra termina agora. Não dá para desfazer.
        </p>
        <UiField
          label="Motivo"
          hint="Só a equipe vê; fica na auditoria."
        >
          <UiInput
            v-model="reason"
            maxlength="200"
            required
          />
        </UiField>
      </form>
      <template #footer>
        <UiButton
          variant="ghost"
          @click="open = false"
        >
          Cancelar
        </UiButton>
        <UiButton
          variant="danger"
          type="submit"
          form="devolver"
          :loading="busy"
        >
          Devolver
        </UiButton>
      </template>
    </UiDialog>
  </div>
</template>

<style scoped>
.panel {
  display: grid;
  gap: var(--space-4);
}

p,
dd {
  margin: 0;
}

.cards {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 14rem), 1fr));
  gap: var(--space-3);
  margin: 0;
}

.cards dt,
.pay {
  color: var(--muted);
  font-size: var(--text-sm);
}

.value {
  font-size: var(--text-xl);
  font-weight: var(--weight-bold);
}

.pay {
  display: block;
  overflow-wrap: anywhere;
}

.note {
  margin-bottom: var(--space-3);
  padding: var(--space-3);
  border-radius: var(--radius-md);
  background: var(--surface-2);
}
</style>
