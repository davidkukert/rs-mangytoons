<script setup lang="ts">
import { Star } from 'lucide-vue-next'
import { RATE_WORK, REMOVE_RATING } from '~/graphql/operations'
import type { WorkDetail, WorkRating } from '~/graphql/types'

/**
 * The reader's own rating of a work, from 1 to 10, in a panel opened by the
 * button. Rating needs a finished chapter; until then the panel says so.
 */
const props = defineProps<{ work: WorkDetail }>()
const emit = defineEmits<{ rated: [WorkRating] }>()

const api = useApi()
const open = ref(false)
const busy = ref(false)
const error = ref<unknown>(null)
const mine = computed(() => props.work.viewer?.rating ?? null)
watch(open, () => (error.value = null))

async function save(score: number | null) {
  if (busy.value) return
  busy.value = true
  error.value = null
  try {
    const d = score === null
      ? await api.request<{ work: WorkRating }>(REMOVE_RATING, { w: props.work.id })
      : await api.request<{ work: WorkRating }>(RATE_WORK, { w: props.work.id, s: score })
    emit('rated', d.work)
    open.value = false
  }
  catch (e) {
    error.value = e
  }
  finally {
    busy.value = false
  }
}
</script>

<template>
  <UiPopover
    v-model:open="open"
    align="start"
  >
    <template #trigger>
      <button
        class="btn btn-lg"
        type="button"
      >
        <Star
          :size="20"
          :fill="mine ? 'currentColor' : 'none'"
          aria-hidden="true"
        />
        {{ mine ? `Sua nota: ${mine}` : 'Avaliar' }}
      </button>
    </template>
    <div class="panel">
      <template v-if="work.viewer?.canRate">
        <p
          id="nota-titulo"
          class="heading"
        >
          Que nota você dá para a obra?
        </p>
        <div
          class="scores"
          role="group"
          aria-labelledby="nota-titulo"
        >
          <button
            v-for="n in 10"
            :key="n"
            class="btn score"
            type="button"
            :aria-label="`Nota ${n} de 10`"
            :aria-pressed="mine === n"
            :aria-disabled="busy"
            @click="save(n)"
          >
            {{ n }}
          </button>
        </div>
        <button
          v-if="mine"
          class="btn btn-ghost btn-sm"
          type="button"
          :aria-disabled="busy"
          @click="save(null)"
        >
          Remover minha nota
        </button>
      </template>
      <template v-else>
        <p class="heading">
          Leia um capítulo primeiro
        </p>
        <p class="hint">
          Você poderá dar uma nota depois de ler um capítulo desta obra até o fim.
        </p>
      </template>
      <p
        v-if="error"
        class="field-error"
        role="alert"
      >
        {{ errorMessage(error) }}
      </p>
    </div>
  </UiPopover>
</template>

<style scoped>
.panel {
  display: grid;
  gap: var(--space-3);
  justify-items: start;
  padding: var(--space-4);
}

.heading {
  margin: 0;
  font-weight: var(--weight-semibold);
}

.hint {
  margin: 0;
  color: var(--muted);
  font-size: var(--text-sm);
}

.scores {
  display: grid;
  grid-template-columns: repeat(5, minmax(0, 1fr));
  gap: var(--space-2);
  width: 100%;
}

.score {
  padding-inline: 0;
  font-variant-numeric: tabular-nums;
}

.score[aria-pressed='true'] {
  border-color: var(--accent);
  background: var(--accent);
  color: var(--accent-fg);
}
</style>
