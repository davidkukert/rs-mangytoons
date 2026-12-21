<script setup lang="ts">
import { Check, Circle } from 'lucide-vue-next'
import { PASSWORD_MIN, passwordChecks, passwordStrength, STRENGTH_LABEL } from '~/utils/account'

/**
 * Strength meter and the policy checklist under a new-password field. The
 * meter is decorative; the label and checklist carry the information.
 */
const props = defineProps<{ password: string, id?: string }>()
const score = computed(() => passwordStrength(props.password))
const checks = computed(() => passwordChecks(props.password))
const RULES = computed(() => [
  { ok: checks.value.length, text: `${PASSWORD_MIN} caracteres ou mais` },
  { ok: checks.value.mix, text: 'Letras e números ou símbolos' },
])
</script>

<template>
  <div
    :id="id"
    class="strength"
    :data-score="score"
  >
    <div
      class="meter"
      aria-hidden="true"
    >
      <span
        v-for="n in 4"
        :key="n"
        :class="{ on: n <= score }"
      />
    </div>
    <p
      class="label"
      aria-live="polite"
    >
      <template v-if="score">
        Força da senha: <strong>{{ STRENGTH_LABEL[score] }}</strong>
      </template>
    </p>
    <ul class="rules">
      <li
        v-for="r in RULES"
        :key="r.text"
        :class="{ ok: r.ok }"
      >
        <component
          :is="r.ok ? Check : Circle"
          :size="14"
          aria-hidden="true"
        />
        {{ r.text }}<span class="sr-only">{{ r.ok ? ' (atendido)' : ' (pendente)' }}</span>
      </li>
    </ul>
  </div>
</template>

<style scoped>
.strength {
  display: grid;
  gap: var(--space-1-5);
  --level: var(--border-strong);
}

.strength[data-score='1'] {
  --level: var(--danger);
}

.strength[data-score='2'] {
  --level: var(--warn);
}

.strength[data-score='3'],
.strength[data-score='4'] {
  --level: var(--ok);
}

.meter {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: var(--space-1);
}

.meter span {
  height: var(--space-1);
  border-radius: var(--radius-full);
  background: var(--surface-2);
  transition: background var(--duration-base) var(--ease-out);
}

.meter span.on {
  background: var(--level);
}

.label {
  min-height: 1lh;
  margin: 0;
  font-size: var(--text-sm);
  color: var(--muted);
}

.label strong {
  color: var(--fg);
}

.rules {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1) var(--space-4);
  margin: 0;
  padding: 0;
  list-style: none;
  font-size: var(--text-sm);
  color: var(--muted);
}

.rules li {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1-5);
}

.rules li.ok {
  color: var(--ok);
}
</style>
