<script setup lang="ts">
import { YEAR } from '~/utils/stats'

const props = defineProps<{ periods: number[] }>()
const days = defineModel<number>({ required: true })

function move(step: number) {
  const n = props.periods.length
  days.value = props.periods[(props.periods.indexOf(days.value) + step + n) % n]!
}
</script>

<template>
  <div
    class="periods"
    role="radiogroup"
    aria-label="Período"
  >
    <button
      v-for="p in periods"
      :key="p"
      type="button"
      role="radio"
      class="period"
      :aria-checked="days === p"
      :tabindex="days === p ? 0 : -1"
      @click="days = p"
      @keydown.right.prevent="move(1)"
      @keydown.left.prevent="move(-1)"
    >
      {{ p === YEAR ? '1 ano' : `${p} dias` }}
    </button>
  </div>
</template>

<style scoped>
.periods {
  display: inline-flex;
  gap: var(--space-0-5);
  padding: var(--space-0-5);
  border-radius: var(--radius-md);
  background: var(--surface-2);
}

.period {
  padding: var(--space-1) var(--space-3);
  border: 0;
  border-radius: var(--radius-sm);
  background: none;
  color: var(--muted);
  font: inherit;
  font-size: var(--text-sm);
  font-weight: var(--weight-medium);
  cursor: pointer;
}

.period[aria-checked='true'] {
  background: var(--surface);
  color: var(--fg);
  box-shadow: var(--shadow-sm);
}
</style>
