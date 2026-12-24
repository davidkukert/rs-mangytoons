<script setup lang="ts">
import type { Order } from '~/graphql/types'

/** How the purchase went, when coming back from the page to pay. */
defineProps<{ order: Order, waiting: boolean, paid: string, soon: string }>()
defineEmits<{ check: [] }>()
</script>

<template>
  <div
    class="card result"
    role="status"
  >
    <template v-if="order.status === 'PAID'">
      <h2>Pagamento confirmado</h2>
      <p>{{ paid }}</p>
    </template>
    <template v-else-if="order.status === 'OPEN'">
      <h2>{{ waiting ? 'Conferindo o pagamento…' : 'O pagamento ainda não chegou' }}</h2>
      <p>{{ soon }}</p>
      <UiButton
        v-if="!waiting"
        size="sm"
        @click="$emit('check')"
      >
        Conferir de novo
      </UiButton>
    </template>
    <template v-else>
      <h2>{{ ORDER_STATUS[order.status] }}</h2>
      <p>Esta compra não está valendo. Se precisar de ajuda, fale com quem vende, no fim da página.</p>
    </template>
  </div>
</template>

<style scoped>
.result {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-3);
  justify-items: start;
}

h2,
p {
  margin: 0;
}

h2 {
  font-size: var(--text-lg);
}
</style>
