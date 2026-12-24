<script setup lang="ts">
import { ExternalLink } from 'lucide-vue-next'
import type { Offer } from '~/graphql/types'

/** Choosing what to buy, the terms and the way to the page to pay. */
const props = defineProps<{
  title: string
  /** what is being chosen, for screen readers */
  legend: string
  options: { id: string, name: string, detail: string, priceCents: number }[]
  offer: Offer
  /** anchor in the page of terms, and the text of the link */
  terms: { hash: string, label: string }
  /** when giving up is not possible any more, besides the days */
  regretNote?: string
  signIn: string
  busy: boolean
}>()
const emit = defineEmits<{ buy: [id: string] }>()
const { signedIn } = useSession()
const chosen = ref('')
watch(() => props.options, (o) => {
  if (!o.some(x => x.id === chosen.value)) chosen.value = o[0]?.id ?? ''
}, { immediate: true })
const option = computed(() => props.options.find(o => o.id === chosen.value))
const accepts = ref(false)
const tried = ref(false)
function submit() {
  tried.value = true
  if (accepts.value && option.value && !props.busy) emit('buy', option.value.id)
}
</script>

<template>
  <form
    class="card"
    aria-labelledby="h-comprar"
    @submit.prevent="submit"
  >
    <h2 id="h-comprar">
      {{ title }}
    </h2>
    <p
      v-if="offer.test"
      class="note"
    >
      Modo de teste: o pagamento é simulado e nada é cobrado.
    </p>
    <fieldset>
      <legend class="sr-only">
        {{ legend }}
      </legend>
      <label
        v-for="o in options"
        :key="o.id"
        class="option"
        :class="{ on: o.id === chosen }"
      >
        <input
          v-model="chosen"
          type="radio"
          name="opcao"
          :value="o.id"
        >
        <span class="what">
          <strong>{{ o.name }}</strong>
          <span class="muted">{{ o.detail }}</span>
        </span>
        <strong class="price">{{ money(o.priceCents) }}</strong>
      </label>
    </fieldset>
    <template v-if="signedIn">
      <slot />
      <label class="check">
        <input
          v-model="accepts"
          type="checkbox"
          :aria-invalid="tried && !accepts"
          :aria-describedby="tried && !accepts ? 'erro-termos' : undefined"
        >
        <span>Li e aceito os <NuxtLink
          :to="`/termos#${terms.hash}`"
          target="_blank"
        >{{ terms.label }}</NuxtLink>.</span>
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
        v-if="option"
        class="summary"
      >
        <p>
          <strong>Resumo:</strong> {{ option.detail }} por {{ money(option.priceCents) }}, num pagamento só. Desistiu em até {{ offer.regretDays }} dias{{ regretNote }}? Devolvemos tudo.
        </p>
        <UiButton
          type="submit"
          variant="primary"
          :icon="ExternalLink"
          :loading="busy"
        >
          Pagar {{ money(option.priceCents) }} com Pix
        </UiButton>
        <p class="muted">
          O pagamento abre na página do provedor de pagamento. Não recebemos os dados do seu banco.
        </p>
      </div>
    </template>
    <UiButton
      v-else
      variant="primary"
      :to="{ path: '/entrar', query: { next: $route.fullPath } }"
    >
      {{ signIn }}
    </UiButton>
  </form>
</template>

<style scoped>
form {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-3);
  justify-items: start;
}

h2,
p {
  margin: 0;
  overflow-wrap: anywhere;
}

h2 {
  font-size: var(--text-lg);
}

.muted {
  color: var(--muted);
  font-size: var(--text-sm);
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

.option {
  display: flex;
  gap: var(--space-3);
  align-items: center;
  padding: var(--space-3);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-md);
  cursor: pointer;
}

.option.on {
  border-color: var(--accent);
  background: var(--surface-2);
}

.what {
  display: grid;
  flex: 1;
  gap: var(--space-1);
  min-width: 0;
  overflow-wrap: anywhere;
}

.price {
  white-space: nowrap;
}

.check,
:slotted(.check) {
  display: flex;
  gap: var(--space-3);
  align-items: baseline;
}

:slotted(.check) .muted {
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
</style>
