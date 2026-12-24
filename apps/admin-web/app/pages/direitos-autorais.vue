<script setup lang="ts">
import { Copyright } from 'lucide-vue-next'
import { COPYRIGHT_CLAIMS, DECIDE_CLAIM, RESEND_CLAIM_ANSWER, SETTLE_CLAIM } from '~/graphql/operations'
import type { Connection } from '~/graphql/types'

/** Requests of copyright holders: what to take down, and what comes back. */
useHead({ title: 'Direitos autorais — Mangytoons Admin' })
interface Claim { id: string, number: number, claimant: string, email: string, role: 'HOLDER' | 'REPRESENTATIVE', holder: string, workId: string | null, workTitle: string, chapters: string, chapterCount: number, proof: string, status: 'OPEN' | 'REJECTED' | 'UPHELD' | 'RESTORED', createdAt: string, dueAt: string, decidedAt: string | null, answer: string, answeredAt: string | null, contest: string, contested: boolean }
const api = useApi()
const { can } = useSession()
const pending = usePendingCounts()

const FILTERS = [
  { value: '', label: 'Esperando resposta' },
  { value: 'UPHELD', label: 'Fora do ar' },
  { value: 'REJECTED', label: 'Recusados' },
  { value: 'RESTORED', label: 'De volta ao ar' },
]
const status = ref('')
const list = usePagedList<Claim>(async after =>
  (await api.request<{ copyrightClaims: Connection<Claim> }>(COPYRIGHT_CLAIMS, { s: status.value || null, after })).copyrightClaims, [status])
const what = (c: Claim) => c.chapters ? `${claimedChapters(c.chapters)} (${c.chapterCount})` : 'A obra inteira'
const late = (c: Claim) => c.status === 'OPEN' && Date.parse(c.dueAt) < Date.now()

// ----- deciding ----------------------------------------------------------------
type Act = 'down' | 'reject' | 'keep' | 'back'
const ACTS: Record<Act, { title: string, text: string, button: string, done: string, danger?: boolean }> = {
  down: { title: 'Tirar do ar', text: 'O conteúdo some do site agora e não pode ser publicado de novo sem uma nova decisão. As moedas usadas nele voltam para quem as gastou.', button: 'Tirar do ar', done: 'Fora do ar.', danger: true },
  reject: { title: 'Recusar o pedido', text: 'O conteúdo continua no site. Se for preciso, dá para aceitar depois.', button: 'Recusar', done: 'Pedido recusado.' },
  keep: { title: 'Manter fora do ar', text: 'A contestação é recusada, e quem publicou vê o motivo.', button: 'Manter fora do ar', done: 'Continua fora do ar.' },
  back: { title: 'Pôr de volta no ar', text: 'Tudo volta como estava antes da retirada. As moedas já devolvidas ficam com os leitores.', button: 'Pôr de volta', done: 'De volta ao ar.' },
}
const act = ref<{ claim: Claim, kind: Act } | null>(null)
const answer = ref('')
const busy = ref(false)
function start(claim: Claim, kind: Act) {
  answer.value = ''
  act.value = { claim, kind }
}
async function run() {
  if (!act.value) return
  const { claim, kind } = act.value
  busy.value = true
  const ok = await withFeedback(() => kind === 'down' || kind === 'reject'
    ? api.request(DECIDE_CLAIM, { id: claim.id, d: kind === 'down', a: answer.value })
    : api.request(SETTLE_CLAIM, { id: claim.id, b: kind === 'back', a: answer.value }), ACTS[kind].done)
  busy.value = false
  if (ok) act.value = null
  // also after a failure: someone else may have decided it
  await Promise.all([list.refresh(), pending.refresh()])
}
async function resend(c: Claim) {
  busy.value = true
  const ok = await withFeedback(async () => {
    const d = await api.request<{ resendClaimAnswer: { answeredAt: string | null } }>(RESEND_CLAIM_ANSWER, { id: c.id })
    if (!d.resendClaimAnswer.answeredAt) throw new Error('O e-mail não saiu de novo. Veja os envios ou escreva direto para a pessoa.')
  }, 'Resposta enviada.')
  busy.value = false
  if (ok) await list.refresh()
}
</script>

<template>
  <div>
    <h1>Direitos autorais</h1>
    <div class="toolbar">
      <div class="field">
        <label for="situacao">Situação</label>
        <select
          id="situacao"
          v-model="status"
          class="input"
        >
          <option
            v-for="f in FILTERS"
            :key="f.value"
            :value="f.value"
          >
            {{ f.label }}
          </option>
        </select>
      </div>
    </div>
    <StateBlock
      :pending="list.pending.value && !list.rows.value.length"
      :error="list.rows.value.length ? null : list.error.value"
      @retry="list.refresh"
    >
      <ul
        v-if="list.rows.value.length"
        class="claims"
        aria-label="Pedidos"
      >
        <li
          v-for="c in list.rows.value"
          :key="c.id"
          class="card"
        >
          <h2>
            <NuxtLink
              v-if="c.workId && can('works.manage')"
              :to="`/obras/${c.workId}`"
            >
              {{ c.workTitle }}
            </NuxtLink>
            <template v-else>
              {{ c.workTitle }}
            </template>
          </h2>
          <p class="muted">
            Pedido nº {{ c.number }} · {{ what(c) }} · {{ relativeTime(c.createdAt) }}
          </p>
          <p v-if="c.status === 'OPEN'">
            <UiBadge :tone="late(c) ? 'danger' : 'neutral'">
              {{ late(c) ? 'Atrasado: era para' : 'Responder até' }} {{ formatDateTime(c.dueAt) }}
            </UiBadge>
          </p>
          <dl>
            <div>
              <dt>Quem pede</dt>
              <dd>
                {{ c.claimant }}{{ c.role === 'HOLDER' ? ', titular' : `, representa ${c.holder}` }} · <a :href="`mailto:${c.email}`">{{ c.email }}</a>
              </dd>
            </div>
            <div>
              <dt>Prova</dt>
              <dd class="long">
                {{ c.proof }}
              </dd>
            </div>
            <div v-if="c.contest">
              <dt>Contestação de quem publicou</dt>
              <dd class="long">
                {{ c.contest }}
              </dd>
            </div>
            <div v-if="c.decidedAt">
              <dt>Decisão em {{ formatDateTime(c.decidedAt) }}</dt>
              <dd class="long">
                {{ c.answer || 'Sem mensagem.' }}
              </dd>
            </div>
          </dl>
          <p
            v-if="c.decidedAt && !c.answeredAt"
            class="alert alert-error"
          >
            O e-mail com a decisão não foi enviado.
            <UiButton
              size="sm"
              :disabled="busy"
              :aria-label="`Enviar de novo a resposta do pedido nº ${c.number}`"
              @click="resend(c)"
            >
              Enviar de novo
            </UiButton>
          </p>
          <div class="buttons">
            <UiButton
              v-if="c.status === 'OPEN' || c.status === 'REJECTED'"
              variant="danger"
              size="sm"
              :aria-label="`Tirar do ar, pedido nº ${c.number}`"
              @click="start(c, 'down')"
            >
              Tirar do ar
            </UiButton>
            <UiButton
              v-if="c.status === 'OPEN'"
              size="sm"
              :aria-label="`Recusar o pedido nº ${c.number}`"
              @click="start(c, 'reject')"
            >
              Recusar
            </UiButton>
            <UiButton
              v-if="c.contested"
              size="sm"
              :aria-label="`Manter fora do ar, pedido nº ${c.number}`"
              @click="start(c, 'keep')"
            >
              Manter fora do ar
            </UiButton>
            <UiButton
              v-if="c.status === 'UPHELD'"
              size="sm"
              :aria-label="`Pôr de volta no ar, pedido nº ${c.number}`"
              @click="start(c, 'back')"
            >
              Pôr de volta no ar
            </UiButton>
          </div>
        </li>
      </ul>
      <UiEmptyState
        v-else
        :icon="Copyright"
        :title="status ? 'Nada por aqui' : 'Nenhum pedido esperando'"
        :description="status ? 'Os pedidos com esta situação aparecem aqui.' : 'Quando alguém pedir a retirada de uma obra e confirmar o e-mail, o pedido aparece aqui.'"
      />
      <UiButton
        v-if="list.hasMore.value"
        class="more"
        :loading="list.loadingMore.value"
        @click="list.loadMore"
      >
        Carregar mais
      </UiButton>
    </StateBlock>

    <UiDialog
      :open="!!act"
      :title="act ? ACTS[act.kind].title : ''"
      size="sm"
      @update:open="v => { if (!v) act = null }"
    >
      <form
        v-if="act"
        id="decidir"
        @submit.prevent="run"
      >
        <p>
          <strong>{{ act.claim.workTitle }}</strong> · {{ what(act.claim) }}
        </p>
        <p>{{ ACTS[act.kind].text }}</p>
        <UiField
          :label="act.kind === 'down' ? 'Mensagem (opcional)' : 'Motivo'"
          hint="Vai no e-mail para quem pediu e fica na auditoria."
        >
          <UiTextarea
            v-model="answer"
            rows="5"
            maxlength="4000"
            :required="act.kind !== 'down'"
            :minlength="act.kind === 'down' ? undefined : 10"
          />
        </UiField>
      </form>
      <template #footer>
        <UiButton
          variant="ghost"
          @click="act = null"
        >
          Cancelar
        </UiButton>
        <UiButton
          v-if="act"
          type="submit"
          form="decidir"
          :variant="ACTS[act.kind].danger ? 'danger' : 'primary'"
          :loading="busy"
        >
          {{ ACTS[act.kind].button }}
        </UiButton>
      </template>
    </UiDialog>
  </div>
</template>

<style scoped>
.claims,
.card,
dl,
#decidir {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-3);
  margin: 0;
}

.claims {
  gap: var(--space-4);
  max-width: 56rem;
  padding: 0;
  list-style: none;
}

h2,
p,
dd {
  margin: 0;
  overflow-wrap: anywhere;
}

h2 {
  font-size: var(--text-lg);
}

dt {
  color: var(--muted);
  font-size: var(--text-sm);
}

.long {
  white-space: pre-line;
}

.alert {
  flex-wrap: wrap;
}

.buttons {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}

.more {
  margin-top: var(--space-4);
}
</style>
