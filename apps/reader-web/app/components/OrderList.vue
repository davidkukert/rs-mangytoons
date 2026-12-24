<script setup lang="ts">
import { REGRET_ORDER } from '~/graphql/operations'
import type { Order } from '~/graphql/types'

/** Purchases of the reader, with giving up within the time of the law. */
defineProps<{ orders: Order[] }>()
const emit = defineEmits<{ changed: [] }>()
const api = useApi()
const toast = useUiToast()
/** The rules of the store: the app sells nothing and doesn't say where to buy. */
const inApp = isApp()

const giving = ref<Order | null>(null)
const asking = computed({
  get: () => !!giving.value,
  set: (v) => {
    if (!v) giving.value = null
  },
})
const saving = ref(false)
async function regret() {
  if (!giving.value || saving.value) return
  saving.value = true
  try {
    await api.request(REGRET_ORDER, { id: giving.value.id })
    toast.push({ title: 'Compra desfeita: o dinheiro volta para você', tone: 'ok' })
    giving.value = null
    emit('changed')
  }
  catch (e) {
    toast.push({ title: 'Não foi possível desistir', description: errorMessage(e), tone: 'danger' })
  }
  finally {
    saving.value = false
  }
}
</script>

<template>
  <section
    class="card purchases"
    aria-labelledby="h-compras"
  >
    <h2 id="h-compras">
      Suas compras
    </h2>
    <ul>
      <li
        v-for="o in orders"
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

    <UiDialog
      v-model:open="asking"
      title="Desistir da compra?"
      size="sm"
    >
      <p v-if="giving">
        Devolvemos {{ money(giving.priceCents) }} pelo mesmo meio do pagamento.
        <template v-if="giving.coins">
          As {{ coins(giving.coins) }} desta compra saem da sua carteira agora.
        </template>
        <template v-else>
          O acesso desta compra termina agora, e a renovação é desligada.
        </template>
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
  </section>
</template>

<style scoped>
.purchases,
ul {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-4);
}

h2,
p {
  margin: 0;
}

h2 {
  font-size: var(--text-lg);
}

ul {
  margin: 0;
  padding: 0;
  list-style: none;
}

li {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2) var(--space-3);
  align-items: center;
}

.what {
  display: grid;
  flex: 1 1 12rem;
  gap: var(--space-1);
  min-width: 0;
  overflow-wrap: anywhere;
}

.muted {
  color: var(--muted);
  font-size: var(--text-sm);
}

.id {
  font-size: var(--text-xs);
}
</style>
