<script setup lang="ts">
import { Coins } from 'lucide-vue-next'
import { BUY_COINS, MY_COINS, MY_COIN_ENTRIES, OFFER } from '~/graphql/operations'
import type { CoinEntry, Connection, Offer, Order, Wallet } from '~/graphql/types'

/** Coins of the reader: how many, buying with Pix and what happened to them. */
useHead({ title: 'Minhas moedas — Mangytoons' })
const api = useApi()
const toast = useUiToast()
const { signedIn } = useSession()
/** The rules of the store: the app sells nothing and doesn't say where to buy. */
const inApp = isApp()

const offer = useAsync(async () => (await api.request<{ offer: Offer }>(OFFER)).offer)
const mine = useAsync(async () => (signedIn.value ? (await api.request<{ myCoins: Wallet }>(MY_COINS)).myCoins : null), { watch: [signedIn] })
const wallet = computed(() => mine.data.value)
const NOTHING: Connection<CoinEntry> = { nodes: [], totalCount: 0, pageInfo: { hasNextPage: false, endCursor: null } }
const statement = useMore<CoinEntry>(async after => (signedIn.value ? (await api.request<{ myCoinEntries: Connection<CoinEntry> }>(MY_COIN_ENTRIES, { after })).myCoinEntries : NOTHING), [signedIn])
const refresh = () => Promise.all([mine.refresh(), statement.refresh()])

const options = computed(() => (offer.data.value?.packages ?? []).map(p => ({
  id: p.id, name: p.name, priceCents: p.priceCents, detail: coins(p.coins),
})))
const buying = ref(false)
async function buy(id: string) {
  buying.value = true
  try {
    const { buyCoins: order } = await api.request<{ buyCoins: Order }>(BUY_COINS, { p: id, t: true })
    // the page of the provider comes back here
    location.assign(order.checkoutUrl!)
  }
  catch (e) {
    toast.push({ title: 'Não foi possível abrir o pagamento', description: errorMessage(e), tone: 'danger' })
    buying.value = false
  }
}
const { order, waiting, check } = useOrderCheck(refresh)
</script>

<template>
  <div class="page">
    <h1>Minhas moedas</h1>
    <p>
      Use moedas para liberar capítulos pagos, um de cada vez. O capítulo fica liberado na sua conta, e as moedas não vencem.
    </p>

    <OrderResult
      v-if="order"
      :order="order"
      :waiting="waiting"
      paid="Obrigado! As moedas já estão na sua carteira."
      soon="Assim que ele for confirmado, as moedas entram na sua carteira, mesmo que você feche esta página."
      @check="check(5)"
    />

    <StateBlock
      :pending="(offer.pending.value && !offer.data.value) || (mine.pending.value && !wallet && signedIn)"
      :error="offer.data.value ? mine.error.value : offer.error.value"
      @retry="() => { offer.refresh(); refresh() }"
    >
      <section
        v-if="wallet"
        class="card"
        aria-labelledby="h-saldo"
      >
        <h2 id="h-saldo">
          Saldo
        </h2>
        <p class="balance">
          <Coins
            :size="28"
            aria-hidden="true"
          />
          {{ coins(wallet.balance.total) }}
        </p>
        <p v-if="wallet.balance.total < 0">
          Uma compra foi devolvida depois que as moedas dela foram usadas. Você volta a liberar capítulos quando o saldo cobrir a diferença.
        </p>
        <p
          v-else-if="wallet.balance.given > 0"
          class="muted"
        >
          {{ coins(wallet.balance.given) }} de presente. Elas são usadas primeiro.
        </p>
      </section>

      <PurchaseForm
        v-if="offer.data.value?.open && options.length && !inApp"
        title="Comprar moedas"
        legend="Pacote de moedas"
        :options="options"
        :offer="offer.data.value"
        :terms="{ hash: 'moedas', label: 'termos das moedas' }"
        regret-note=" e ainda tem todas as moedas da compra"
        sign-in="Entrar para comprar"
        :busy="buying"
        @buy="buy"
      />
      <UiEmptyState
        v-else-if="!inApp && !wallet?.orders.length"
        title="Nenhum pacote de moedas à venda agora"
        description="Volte mais tarde ou continue lendo os capítulos grátis."
      />
      <UiButton
        v-if="inApp && !signedIn"
        variant="primary"
        :to="{ path: '/entrar', query: { next: $route.fullPath } }"
      >
        Entrar na minha conta
      </UiButton>
      <p
        v-else-if="inApp"
        class="muted"
      >
        O aplicativo não vende moedas. As que você já tem funcionam normalmente aqui.
      </p>

      <section
        v-if="statement.total.value"
        class="card"
        aria-labelledby="h-extrato"
      >
        <h2 id="h-extrato">
          Extrato
        </h2>
        <ul>
          <li
            v-for="e in statement.items.value"
            :key="e.id"
          >
            <span class="what">
              {{ entryLabel(e) }}
              <time
                class="muted"
                :datetime="e.createdAt"
              >{{ longDate(e.createdAt) }}</time>
            </span>
            <strong :class="{ in: e.coins > 0 }">{{ e.coins > 0 ? '+' : '−' }}{{ coins(Math.abs(e.coins)) }}</strong>
          </li>
        </ul>
        <UiButton
          v-if="statement.hasMore.value"
          size="sm"
          :loading="statement.loadingMore.value"
          @click="statement.loadMore"
        >
          Mostrar mais
        </UiButton>
      </section>

      <OrderList
        v-if="wallet?.orders.length"
        :orders="wallet.orders"
        @changed="refresh"
      />
      <SellerInfo
        v-if="offer.data.value?.seller && (!inApp || wallet?.orders.length)"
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
  font-size: var(--text-lg);
}

.card {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-3);
}

.balance {
  display: flex;
  gap: var(--space-2);
  align-items: center;
  font-size: var(--text-2xl);
  font-weight: var(--weight-semibold);
}

.balance svg {
  flex: none;
  color: var(--accent);
}

.muted {
  color: var(--muted);
  font-size: var(--text-sm);
}

ul {
  display: grid;
  gap: var(--space-3);
  margin: 0;
  padding: 0;
  list-style: none;
}

li {
  display: flex;
  gap: var(--space-3);
  align-items: baseline;
  justify-content: space-between;
}

li + li {
  padding-top: var(--space-3);
  border-top: var(--border-width) solid var(--border);
}

.what {
  display: grid;
  gap: var(--space-1);
  min-width: 0;
  overflow-wrap: anywhere;
}

li strong {
  white-space: nowrap;
}

li .in {
  color: var(--ok);
}
</style>
