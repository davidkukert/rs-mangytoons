<script setup lang="ts">
import { MailCheck, Send } from 'lucide-vue-next'
import { DELIVERY_OVERVIEW, DELIVERY_PROBLEMS, RETRY_DELIVERY, SEND_TEST_EMAIL } from '~/graphql/operations'
import type { Connection } from '~/graphql/types'

/** Push messages and daily e-mails: what went out and what failed. */
useHead({ title: 'Envios — Mangytoons Admin' })
const api = useApi()
const toast = useToast()

type Channel = 'PUSH' | 'EMAIL'
type Status = 'PENDING' | 'SENT' | 'FAILED'
interface Overview { pushAvailable: boolean, emailAvailable: boolean, browsers: number, readers: number, totals: { channel: Channel, status: Status, count: number }[] }
interface Problem { id: string, userId: string, username: string, channel: Channel, status: Status, attempts: number, error: string, createdAt: string, nextAttemptAt: string | null }

const overview = useAsync(async () => (await api.request<{ deliveryOverview: Overview }>(DELIVERY_OVERVIEW)).deliveryOverview)
const list = usePagedList<Problem>(async after => (await api.request<{ deliveryProblems: Connection<Problem> }>(DELIVERY_PROBLEMS, { after })).deliveryProblems)
const refresh = () => Promise.all([overview.refresh(), list.refresh()])

const CHANNEL: Record<Channel, string> = { PUSH: 'Push', EMAIL: 'E-mail' }
const cards = computed(() => {
  const o = overview.data.value
  if (!o) return []
  const of = (channel: Channel) => {
    const count = (status: Status) => o.totals.find(t => t.channel === channel && t.status === status)?.count ?? 0
    return { sent: count('SENT'), pending: count('PENDING'), failed: count('FAILED') }
  }
  return [
    { channel: 'PUSH' as const, title: 'Push', on: o.pushAvailable, audience: o.browsers === 1 ? '1 aparelho recebe' : `${o.browsers} aparelhos recebem`, missing: 'Falta a chave PUSH_PRIVATE_KEY na configuração da API.', ...of('PUSH') },
    { channel: 'EMAIL' as const, title: 'E-mail diário', on: o.emailAvailable, audience: o.readers === 1 ? '1 pessoa recebe' : `${o.readers} pessoas recebem`, missing: 'Falta o servidor de e-mail (MAILER e SMTP_*) na configuração da API.', ...of('EMAIL') },
  ]
})

const busy = ref<string | null>(null)
async function retry(p: Problem) {
  busy.value = p.id
  await withFeedback(() => api.request(RETRY_DELIVERY, { id: p.id }), 'De volta à fila de envio.')
  busy.value = null
  await refresh()
}
const testing = ref(false)
const testError = ref('')
async function test() {
  testing.value = true
  testError.value = ''
  try {
    const d = await api.request<{ sendTestEmail: string | null }>(SEND_TEST_EMAIL)
    if (d.sendTestEmail) testError.value = d.sendTestEmail
    else toast.ok('Teste enviado para o seu e-mail.')
  }
  catch (e) {
    toast.error(e)
  }
  finally {
    testing.value = false
  }
}

const density = useTableDensity()
const COLUMNS: UiColumn[] = [
  { key: 'createdAt', label: 'Quando' },
  { key: 'channel', label: 'Canal' },
  { key: 'username', label: 'Para' },
  { key: 'error', label: 'Problema', block: true },
  { key: 'status', label: 'Situação' },
  { key: 'actions', label: 'Ações' },
]
</script>

<template>
  <div>
    <h1>Envios</h1>
    <p class="muted">
      Avisos por push e resumo diário por e-mail, nos últimos 7 dias. Cada leitor escolhe o que recebe.
    </p>
    <StateBlock
      :pending="overview.pending.value && !overview.data.value"
      :error="overview.data.value ? null : overview.error.value"
      @retry="overview.refresh"
    >
      <div class="cards">
        <section
          v-for="c in cards"
          :key="c.channel"
          class="card"
          :aria-labelledby="`h-${c.channel}`"
        >
          <h2 :id="`h-${c.channel}`">
            {{ c.title }}
            <UiBadge :tone="c.on ? 'ok' : 'warn'">
              {{ c.on ? 'Configurado' : 'Desligado' }}
            </UiBadge>
          </h2>
          <p class="muted">
            {{ c.on ? c.audience : c.missing }}
          </p>
          <dl>
            <div><dt>Enviados</dt><dd>{{ c.sent }}</dd></div>
            <div><dt>Na fila</dt><dd>{{ c.pending }}</dd></div>
            <div><dt>Falharam</dt><dd>{{ c.failed }}</dd></div>
          </dl>
          <template v-if="c.channel === 'EMAIL' && c.on">
            <UiButton
              size="sm"
              :icon="MailCheck"
              :loading="testing"
              @click="test"
            >
              Enviar teste para mim
            </UiButton>
            <p
              v-if="testError"
              class="field-error"
              role="alert"
            >
              O servidor de e-mail respondeu: {{ testError }}
            </p>
          </template>
        </section>
      </div>
    </StateBlock>
    <h2 class="problems">
      Problemas
    </h2>
    <StateBlock
      :error="list.error.value && !list.rows.value.length ? list.error.value : null"
      @retry="list.refresh"
    >
      <UiDataTable
        v-model:density="density"
        :columns="COLUMNS"
        :rows="list.rows.value"
        :row-key="p => p.id"
        :loading="list.pending.value"
        label="Envios com problema"
        empty-title="Nenhum problema."
        empty-description="O que falhar aparece aqui e pode ser enviado de novo."
        :empty-icon="Send"
      >
        <template #cell-createdAt="{ row }">
          {{ formatDateTime(row.createdAt) }}
        </template>
        <template #cell-channel="{ row }">
          {{ CHANNEL[row.channel as Channel] }}
        </template>
        <template #cell-username="{ row }">
          {{ row.username }}
        </template>
        <template #cell-error="{ row }">
          <span class="error">{{ row.error }}</span>
        </template>
        <template #cell-status="{ row }">
          <template v-if="row.nextAttemptAt">
            Nova tentativa às {{ new Date(row.nextAttemptAt).toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' }) }}
          </template>
          <template v-else>
            Desistiu após {{ row.attempts === 1 ? '1 tentativa' : `${row.attempts} tentativas` }}
          </template>
        </template>
        <template #cell-actions="{ row }">
          <UiButton
            v-if="row.status === 'FAILED'"
            size="sm"
            :loading="busy === row.id"
            :aria-label="`Enviar de novo para ${row.username}`"
            @click="retry(row)"
          >
            Enviar de novo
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
  </div>
</template>

<style scoped>
.cards {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 18rem), 1fr));
  gap: var(--space-4);
}

.card {
  display: grid;
  gap: var(--space-3);
  align-content: start;
  justify-items: start;
}

h2 {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  align-items: center;
  margin: 0;
  font-size: var(--text-lg);
}

.card p {
  margin: 0;
  overflow-wrap: anywhere;
}

dl {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2) var(--space-6);
  margin: 0;
}

dt {
  color: var(--muted);
  font-size: var(--text-sm);
}

dd {
  margin: 0;
  font-size: var(--text-xl);
  font-weight: var(--weight-bold);
}

.problems {
  margin: var(--space-6) 0 var(--space-3);
}

.error {
  overflow-wrap: anywhere;
}
</style>
