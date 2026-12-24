<script setup lang="ts">
import { BadgeCheck, QrCode } from 'lucide-vue-next'
import { BUY, MY_SUBSCRIPTION, OFFER, SET_RENEWAL } from '~/graphql/operations'
import type { Offer, Order, ReaderSubscription } from '~/graphql/types'

/** Paid access: what it gives, buying with Pix, renewal and purchases. */
useHead({ title: 'Assinatura — Mangytoons' })
const api = useApi()
const toast = useUiToast()
const { signedIn } = useSession()
/** The rules of the store: the app sells nothing and doesn't say where to buy. */
const inApp = isApp()
const { parts } = useSiteParts()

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
const options = computed(() => (offer.data.value?.plans ?? []).map(p => ({
  id: p.id, name: p.name, priceCents: p.priceCents, detail: `${days(p.days)} de acesso${monthly(p) ? ` · ${monthly(p)}` : ''}`,
})))
const renew = ref(false)
const buying = ref(false)
async function buy(id: string) {
  buying.value = true
  try {
    const { buy: order } = await api.request<{ buy: Order }>(BUY, { p: id, r: renew.value, t: true })
    // the page of the provider comes back here
    location.assign(order.checkoutUrl!)
  }
  catch (e) {
    fail('Não foi possível abrir o pagamento', e)
    buying.value = false
  }
}
const { order, waiting, check } = useOrderCheck(mine.refresh)

// ----- renewal ----------------------------------------------------------------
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
</script>

<template>
  <div class="page">
    <h1>Assinatura</h1>
    <p
      v-if="!inApp && parts.sales"
      class="lead"
    >
      Leia todos os capítulos pagos, inclusive os novos, que saem antes para assinantes. Em muitas obras, eles ficam grátis para todos depois de alguns dias. Baixe capítulos para ler sem internet, nas obras que permitem. E navegue sem anúncios.
    </p>

    <OrderResult
      v-if="order"
      :order="order"
      :waiting="waiting"
      paid="Obrigado! Seu acesso já está liberado."
      soon="Assim que ele for confirmado, o acesso é liberado, mesmo que você feche esta página."
      @check="check(5)"
    />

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

      <PurchaseForm
        v-if="offer.data.value?.open && options.length && !inApp"
        :title="sub?.accessUntil ? 'Comprar mais dias' : 'Escolha o período'"
        legend="Período"
        :options="options"
        :offer="offer.data.value"
        :terms="{ hash: 'assinatura', label: 'termos da assinatura' }"
        sign-in="Entrar para assinar"
        :busy="buying"
        @buy="buy"
      >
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
      </PurchaseForm>
      <p
        v-else-if="inApp && !sub?.accessUntil"
        class="note"
      >
        O aplicativo não vende assinaturas. Quem já é assinante tem o acesso normal aqui, com a mesma conta.
      </p>
      <UiEmptyState
        v-else-if="!inApp"
        title="Nenhuma assinatura à venda agora"
        description="Volte mais tarde ou continue lendo os capítulos grátis."
      />

      <OrderList
        v-if="sub?.orders.length"
        :orders="sub.orders"
        @changed="mine.refresh"
      />
      <SellerInfo
        v-if="offer.data.value?.seller && (!inApp || sub?.orders.length)"
        :seller="offer.data.value.seller"
      />
    </StateBlock>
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

.card {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-3);
  justify-items: start;
}

.muted {
  color: var(--muted);
  font-size: var(--text-sm);
}

.note {
  width: 100%;
  padding: var(--space-3);
  border-radius: var(--radius-md);
  background: var(--surface-2);
}
</style>
