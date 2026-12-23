<script setup lang="ts">
import { BadgeCheck, ExternalLink, QrCode } from 'lucide-vue-next'
import { BUY, CHECK_ORDER, MY_SUBSCRIPTION, OFFER, REGRET_ORDER, SET_RENEWAL } from '~/graphql/operations'
import type { Offer, Order, ReaderSubscription } from '~/graphql/types'

/** Paid access: what it gives, buying with Pix, renewal and purchases. */
useHead({ title: 'Assinatura — Mangytoons' })
const api = useApi()
const route = useRoute()
const toast = useUiToast()
const { signedIn } = useSession()
/** The rules of the store: the app sells nothing and doesn't say where to buy. */
const inApp = isApp()

const offer = useAsync(async () => (await api.request<{ offer: Offer }>(OFFER)).offer)
const mine = useAsync(async () => (signedIn.value ? (await api.request<{ mySubscription: ReaderSubscription }>(MY_SUBSCRIPTION)).mySubscription : null), { watch: [signedIn] })
const sub = computed(() => mine.data.value)
/** What renewing starts from: the last plan bought, while it is on sale. */
const usual = computed(() => {
  const name = sub.value?.orders.find(o => o.status === 'PAID')?.planName
  const plans = offer.data.value?.plans ?? []
  return plans.find(p => p.name === name) ?? plans[0]
})
const next = computed(() => sub.value?.orders.find(o => o.status === 'OPEN' && o.isRenewal))

function fail(title: string, e: unknown) {
  toast.push({ title, description: errorMessage(e), tone: 'danger' })
}

// ----- buying -----------------------------------------------------------------
const planId = ref('')
watch(offer.data, (o) => {
  planId.value ||= o?.plans[0]?.id ?? ''
})
const plan = computed(() => offer.data.value?.plans.find(p => p.id === planId.value))
const renew = ref(false)
const accepts = ref(false)
const tried = ref(false)
const buying = ref(false)
async function buy() {
  tried.value = true
  if (!accepts.value || !plan.value || buying.value) return
  buying.value = true
  try {
    const { buy: order } = await api.request<{ buy: Order }>(BUY, { p: plan.value.id, r: renew.value, t: true })
    // the page of the provider comes back here
    location.assign(order.checkoutUrl!)
  }
  catch (e) {
    fail('Não foi possível abrir o pagamento', e)
    buying.value = false
  }
}

// ----- coming back from the page to pay -----------------------------------------
const orderId = computed(() => (typeof route.query.pedido === 'string' ? route.query.pedido : null))
const order = ref<Order | null>(null)
const waiting = ref(false)
let timer: ReturnType<typeof setTimeout> | undefined
/** A Pix takes some seconds: asks for a while, then leaves it to the person. */
async function check(left = 0) {
  clearTimeout(timer)
  if (!orderId.value || !signedIn.value) return
  waiting.value = true
  try {
    order.value = (await api.request<{ checkOrder: Order }>(CHECK_ORDER, { id: orderId.value })).checkOrder
  }
  catch (e) {
    if (!left) fail('Não foi possível conferir o pagamento', e)
  }
  if (order.value?.status === 'OPEN' && left) {
    timer = setTimeout(() => void check(left - 1), 4000)
    return
  }
  waiting.value = false
  if (order.value && order.value.status !== 'OPEN') await mine.refresh()
}
watch([orderId, signedIn], () => void check(20), { immediate: true })
onBeforeUnmount(() => clearTimeout(timer))

// ----- renewal and giving up ------------------------------------------------------
const saving = ref(false)
async function run(title: string, fn: () => Promise<unknown>, done: string) {
  if (saving.value) return false
  saving.value = true
  try {
    await fn()
    await mine.refresh()
    toast.push({ title: done, tone: 'ok' })
    return true
  }
  catch (e) {
    fail(title, e)
    return false
  }
  finally {
    saving.value = false
  }
}
const setRenewal = (p: string | null) => run('Não foi possível salvar', () => api.request(SET_RENEWAL, { p }), p ? 'Renovação ligada' : 'Renovação desligada')

const giving = ref<Order | null>(null)
const asking = computed({
  get: () => !!giving.value,
  set: (v) => {
    if (!v) giving.value = null
  },
})
async function regret() {
  const o = giving.value
  if (o && await run('Não foi possível desistir', () => api.request(REGRET_ORDER, { id: o.id }), 'Compra desfeita: o dinheiro volta para você')) giving.value = null
}
</script>

<template>
  <div class="page">
    <h1>Assinatura</h1>
    <p
      v-if="!inApp"
      class="lead"
    >
      Leia antes de todo mundo os capítulos novos das obras com acesso antecipado. Depois de alguns dias, eles ficam grátis para todos. Baixe capítulos para ler sem internet, nas obras que permitem. E navegue sem anúncios.
    </p>

    <div
      v-if="orderId && order"
      class="card"
      role="status"
    >
      <template v-if="order.status === 'PAID'">
        <h2>Pagamento confirmado</h2>
        <p>Obrigado! Seu acesso já está liberado.</p>
      </template>
      <template v-else-if="order.status === 'OPEN'">
        <h2>{{ waiting ? 'Conferindo o pagamento…' : 'O pagamento ainda não chegou' }}</h2>
        <p>Assim que ele for confirmado, o acesso é liberado, mesmo que você feche esta página.</p>
        <UiButton
          v-if="!waiting"
          size="sm"
          @click="check(5)"
        >
          Conferir de novo
        </UiButton>
      </template>
      <template v-else>
        <h2>{{ ORDER_STATUS[order.status] }}</h2>
        <p>Esta compra não está valendo. Se precisar de ajuda, fale com quem vende, no fim da página.</p>
      </template>
    </div>

    <StateBlock
      :pending="(offer.pending.value && !offer.data.value) || (mine.pending.value && !sub && signedIn)"
      :error="offer.data.value ? mine.error.value : offer.error.value"
      @retry="() => { offer.refresh(); mine.refresh() }"
    >
      <section
        v-if="sub && (sub.accessUntil || sub.renewal || next)"
        class="card"
        aria-labelledby="h-acesso"
      >
        <h2 id="h-acesso">
          <BadgeCheck
            v-if="sub.accessUntil"
            :size="20"
            aria-hidden="true"
          />
          {{ sub.accessUntil ? 'Você é assinante' : 'Seu acesso terminou' }}
        </h2>
        <p v-if="sub.accessUntil">
          Seu acesso vai até <strong>{{ longDate(sub.accessUntil) }}</strong>. Nada é cobrado automaticamente.
        </p>
        <p v-if="next && !inApp">
          A próxima cobrança está pronta: {{ next.planName }}, {{ money(next.priceCents) }}. Os dias se somam aos que você já tem.
        </p>
        <UiButton
          v-if="next?.checkoutUrl && !inApp"
          variant="primary"
          :icon="QrCode"
          :href="next.checkoutUrl"
        >
          Pagar {{ money(next.priceCents) }} com Pix
        </UiButton>
        <template v-if="sub.renewal">
          <p>
            Renovação ligada ({{ sub.renewal.name }}): 5 dias antes do fim, preparamos o Pix e avisamos você.
          </p>
          <UiButton
            size="sm"
            :loading="saving"
            @click="setRenewal(null)"
          >
            Desligar renovação
          </UiButton>
        </template>
        <template v-else-if="usual && !inApp">
          <p>Quer continuar depois? Com a renovação ligada, preparamos o próximo Pix ({{ usual.name }}) e avisamos você antes do fim.</p>
          <UiButton
            size="sm"
            :loading="saving"
            @click="setRenewal(usual.id)"
          >
            Ligar renovação
          </UiButton>
        </template>
      </section>

      <form
        v-if="offer.data.value?.open && !inApp"
        class="card"
        aria-labelledby="h-planos"
        @submit.prevent="buy"
      >
        <h2 id="h-planos">
          {{ sub?.accessUntil ? 'Comprar mais dias' : 'Escolha o período' }}
        </h2>
        <p
          v-if="offer.data.value.test"
          class="note"
        >
          Modo de teste: o pagamento é simulado e nada é cobrado.
        </p>
        <fieldset>
          <legend class="sr-only">
            Período
          </legend>
          <label
            v-for="p in offer.data.value.plans"
            :key="p.id"
            class="plan"
            :class="{ on: p.id === planId }"
          >
            <input
              v-model="planId"
              type="radio"
              name="plano"
              :value="p.id"
            >
            <span class="what">
              <strong>{{ p.name }}</strong>
              <span class="muted">{{ days(p.days) }} de acesso{{ monthly(p) ? ` · ${monthly(p)}` : '' }}</span>
            </span>
            <strong class="price">{{ money(p.priceCents) }}</strong>
          </label>
        </fieldset>
        <template v-if="signedIn">
          <label class="check">
            <input
              v-model="renew"
              type="checkbox"
            >
            <span>
              Renovar: preparar o próximo Pix 5 dias antes do fim e me avisar.
              <span class="muted">Você confirma cada pagamento no seu banco e pode desligar quando quiser.</span>
            </span>
          </label>
          <label class="check">
            <input
              v-model="accepts"
              type="checkbox"
              :aria-invalid="tried && !accepts"
              :aria-describedby="tried && !accepts ? 'erro-termos' : undefined"
            >
            <span>Li e aceito os <NuxtLink
              to="/termos#assinatura"
              target="_blank"
            >termos da assinatura</NuxtLink>.</span>
          </label>
          <p
            v-if="tried && !accepts"
            id="erro-termos"
            class="field-error"
            role="alert"
          >
            Para comprar, aceite os termos.
          </p>
          <div
            v-if="plan"
            class="summary"
          >
            <p>
              <strong>Resumo:</strong> {{ days(plan.days) }} de acesso por {{ money(plan.priceCents) }}, num pagamento só. Desistiu em até {{ offer.data.value.regretDays }} dias? Devolvemos tudo.
            </p>
            <UiButton
              type="submit"
              variant="primary"
              :icon="ExternalLink"
              :loading="buying"
            >
              Pagar {{ money(plan.priceCents) }} com Pix
            </UiButton>
            <p class="muted">
              O pagamento abre na página do Mercado Pago. Não recebemos os dados do seu banco.
            </p>
          </div>
        </template>
        <UiButton
          v-else
          variant="primary"
          :to="{ path: '/entrar', query: { next: $route.fullPath } }"
        >
          Entrar para assinar
        </UiButton>
      </form>
      <p
        v-else-if="inApp && !sub?.accessUntil"
        class="note"
      >
        O aplicativo não vende assinaturas. Quem já é assinante tem o acesso normal aqui, com a mesma conta.
      </p>
      <UiEmptyState
        v-else-if="!inApp"
        title="Nenhuma assinatura à venda agora"
        description="Todos os capítulos ficam grátis depois de alguns dias."
      />

      <section
        v-if="sub?.orders.length"
        class="card"
        aria-labelledby="h-compras"
      >
        <h2 id="h-compras">
          Suas compras
        </h2>
        <ul class="orders">
          <li
            v-for="o in sub.orders"
            :key="o.id"
          >
            <div class="what">
              <strong>{{ o.planName }} · {{ money(o.priceCents) }}</strong>
              <span class="muted">{{ ORDER_STATUS[o.status] }} · {{ longDate(o.paidAt ?? o.createdAt) }}</span>
              <span class="muted id">Pedido {{ o.id }}</span>
            </div>
            <UiButton
              v-if="o.canRegret"
              size="sm"
              :aria-label="`Desistir da compra de ${longDate(o.paidAt!)}`"
              @click="giving = o"
            >
              Desistir da compra
            </UiButton>
            <UiButton
              v-else-if="o.checkoutUrl && !inApp"
              size="sm"
              :href="o.checkoutUrl"
              :aria-label="`Pagar o pedido de ${longDate(o.createdAt)}`"
            >
              Pagar
            </UiButton>
          </li>
        </ul>
      </section>

      <section
        v-if="offer.data.value?.seller && (!inApp || sub?.orders.length)"
        class="seller"
        aria-labelledby="h-vendedor"
      >
        <h2 id="h-vendedor">
          Quem vende
        </h2>
        <p>
          {{ offer.data.value.seller.name }} · {{ offer.data.value.seller.document }}<br>
          {{ offer.data.value.seller.address }}<br>
          <a :href="`mailto:${offer.data.value.seller.email}`">{{ offer.data.value.seller.email }}</a>
        </p>
      </section>
    </StateBlock>

    <UiDialog
      v-model:open="asking"
      title="Desistir da compra?"
      size="sm"
    >
      <p v-if="giving">
        Devolvemos {{ money(giving.priceCents) }} pelo mesmo meio do pagamento. O acesso desta compra termina agora, e a renovação é desligada.
      </p>
      <template #footer>
        <UiButton
          variant="ghost"
          @click="asking = false"
        >
          Manter
        </UiButton>
        <UiButton
          variant="danger"
          :loading="saving"
          @click="regret"
        >
          Desistir e receber de volta
        </UiButton>
      </template>
    </UiDialog>
  </div>
</template>

<style scoped>
.page {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-5);
  max-width: 44rem;
  margin: 0 auto;
}

h1,
h2,
p {
  margin: 0;
  overflow-wrap: anywhere;
}

h2 {
  display: flex;
  gap: var(--space-2);
  align-items: center;
  font-size: var(--text-lg);
}

h2 svg {
  flex: none;
  color: var(--accent);
}

.card,
.seller {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-3);
  justify-items: start;
}

.seller,
.muted {
  color: var(--muted);
  font-size: var(--text-sm);
}

.seller h2 {
  font-size: var(--text-base);
}

fieldset {
  display: grid;
  gap: var(--space-2);
  width: 100%;
  min-width: 0;
  margin: 0;
  padding: 0;
  border: 0;
}

.plan {
  display: flex;
  gap: var(--space-3);
  align-items: center;
  padding: var(--space-3);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-md);
  cursor: pointer;
}

.plan.on {
  border-color: var(--accent);
  background: var(--surface-2);
}

.what {
  display: grid;
  flex: 1;
  gap: var(--space-1);
  min-width: 0;
}

.price {
  white-space: nowrap;
}

.check {
  display: flex;
  gap: var(--space-3);
  align-items: baseline;
}

.check .muted {
  display: block;
}

.note,
.summary {
  width: 100%;
  padding: var(--space-3);
  border-radius: var(--radius-md);
  background: var(--surface-2);
}

.summary {
  display: grid;
  gap: var(--space-3);
  justify-items: start;
}

.orders {
  display: grid;
  gap: var(--space-4);
  width: 100%;
  margin: 0;
  padding: 0;
  list-style: none;
}

.orders li {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2) var(--space-3);
  align-items: center;
}

.orders .what {
  flex-basis: 12rem;
}

.id {
  font-size: var(--text-xs);
  overflow-wrap: anywhere;
}
</style>
