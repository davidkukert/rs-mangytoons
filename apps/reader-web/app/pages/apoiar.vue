<script setup lang="ts">
import { Heart, QrCode } from 'lucide-vue-next'
import { DONATION_PAID, START_DONATION } from '~/graphql/operations'

/** Giving to the site with Pix, without leaving it. Gives nothing in return. */
useHead({ title: 'Apoie o Mangytoons — Mangytoons' })
const api = useApi()
const toast = useUiToast()
const { parts, known } = useSiteParts()
const inApp = isApp()

// ----- how much -----------------------------------------------------------------
const chosen = ref<number | 'other'>(1000)
const other = ref('')
const error = ref('')
const cents = computed(() => (chosen.value === 'other' ? centsOf(other.value) : chosen.value))
watch([chosen, other], () => {
  error.value = ''
})
const starting = ref(false)
async function start() {
  const c = cents.value
  if (starting.value) return
  if (c === null || c < DONATION_MIN || c > DONATION_MAX) {
    error.value = `Informe um valor de ${money(DONATION_MIN)} a ${money(DONATION_MAX)}.`
    return
  }
  starting.value = true
  try {
    const { startDonation: d } = await api.request<{ startDonation: { reference: string, url: string } }>(START_DONATION, { c })
    follow({ ...d, cents: c })
  }
  catch (e) {
    toast.push({ title: 'Não foi possível abrir o Pix', description: errorMessage(e), tone: 'danger' })
  }
  starting.value = false
}

// ----- the payment ----------------------------------------------------------------
const pending = ref<PendingDonation | null>(null)
const thanked = ref(false)
const frame = useTemplateRef<HTMLElement>('frame')
let timer: ReturnType<typeof setTimeout> | undefined
let since = 0
/** While the page to pay is open, up to an hour: less often as time goes by. */
async function check() {
  clearTimeout(timer)
  const d = pending.value
  if (!d) return
  const paid = await api.request<{ donationPaid: boolean }>(DONATION_PAID, { r: d.reference }).then(r => r.donationPaid, () => false)
  if (pending.value !== d) return
  if (paid) {
    stop()
    thanked.value = true
    return
  }
  const waited = Date.now() - since
  if (waited < 3_600_000) timer = setTimeout(() => void check(), waited < 300_000 ? 4000 : 15_000)
}
function follow(d: PendingDonation) {
  pending.value = d
  thanked.value = false
  since = Date.now()
  keepDonation(d)
  void check()
  void nextTick(() => {
    frame.value?.focus({ preventScroll: true })
    frame.value?.scrollIntoView()
  })
}
function stop() {
  clearTimeout(timer)
  pending.value = null
  keepDonation(null)
}
// back from the app of the bank
function onVisible() {
  if (document.visibilityState === 'visible') void check()
}
onMounted(() => {
  const d = keptDonation()
  if (d) follow(d)
  document.addEventListener('visibilitychange', onVisible)
})
onBeforeUnmount(() => {
  clearTimeout(timer)
  document.removeEventListener('visibilitychange', onVisible)
})
</script>

<template>
  <div class="page">
    <h1>Apoie o Mangytoons</h1>
    <div
      v-if="thanked"
      class="card"
      role="status"
    >
      <h2>
        <Heart
          :size="20"
          aria-hidden="true"
        />
        Recebemos sua doação. Obrigado!
      </h2>
      <p>Você ajudou a manter o site no ar.</p>
      <UiButton to="/catalogo">
        Voltar a ler
      </UiButton>
    </div>

    <section
      v-else-if="pending"
      ref="frame"
      class="card"
      aria-labelledby="h-pagar"
      tabindex="-1"
    >
      <h2 id="h-pagar">
        Doar {{ money(pending.cents) }} com Pix
      </h2>
      <p>Pague com o QR code ou com o código “copia e cola” no aplicativo do seu banco. Depois, volte aqui: a confirmação aparece sozinha.</p>
      <!-- can't take the person away from the site -->
      <iframe
        :src="pending.url"
        title="Pagamento por Pix no LivePix"
        sandbox="allow-scripts allow-same-origin allow-forms allow-popups"
        allow="clipboard-write"
        referrerpolicy="origin"
      />
      <p
        class="muted"
        role="status"
      >
        Esperando o pagamento…
      </p>
      <div class="actions">
        <UiButton
          size="sm"
          @click="stop"
        >
          Mudar o valor
        </UiButton>
        <!-- the app has no other tab: it would lose this page -->
        <a
          v-if="!inApp"
          :href="pending.url"
          target="_blank"
          rel="noopener noreferrer"
        >Não apareceu? Abrir em outra aba</a>
      </div>
    </section>

    <form
      v-else-if="parts.donations"
      class="card"
      novalidate
      aria-labelledby="h-valor"
      @submit.prevent="start"
    >
      <p>Se você gosta de ler aqui, pode ajudar a pagar os servidores. Doar é voluntário, e tudo continua igual para quem não doa.</p>
      <p
        v-if="parts.donationsTest"
        class="note"
      >
        Modo de teste: a doação é simulada e nada é cobrado.
      </p>
      <h2 id="h-valor">
        Quanto você quer doar?
      </h2>
      <fieldset>
        <legend class="sr-only">
          Valor da doação
        </legend>
        <label
          v-for="o in DONATION_OPTIONS"
          :key="o"
          class="option"
          :class="{ on: chosen === o }"
        >
          <input
            v-model="chosen"
            type="radio"
            name="valor"
            :value="o"
          >
          {{ money(o) }}
        </label>
        <label
          class="option"
          :class="{ on: chosen === 'other' }"
        >
          <input
            v-model="chosen"
            type="radio"
            name="valor"
            value="other"
          >
          Outro valor
        </label>
      </fieldset>
      <UiField
        v-if="chosen === 'other'"
        label="Valor em reais"
        :error="error"
      >
        <UiInput
          v-model="other"
          inputmode="decimal"
          maxlength="12"
          placeholder="15,00"
        />
      </UiField>
      <UiButton
        type="submit"
        variant="primary"
        :icon="QrCode"
        :loading="starting"
      >
        {{ cents ? `Doar ${money(cents)} com Pix` : 'Doar com Pix' }}
      </UiButton>
      <ul class="muted">
        <li>A doação não libera capítulos nem dá vantagens.</li>
        <li>Só para maiores de 18 anos.</li>
        <li>O pagamento é feito pelo LivePix e, pelas regras dele, não tem devolução. Confira o valor antes de pagar.</li>
      </ul>
      <p class="muted">
        Não guardamos quem doou nem quanto. Leia os <NuxtLink to="/termos#doacoes">termos das doações</NuxtLink>.
      </p>
    </form>

    <UiEmptyState
      v-else-if="known"
      title="As doações estão desligadas agora"
      description="Obrigado pela vontade de ajudar!"
      :icon="Heart"
    >
      <UiButton to="/catalogo">
        Ver o catálogo
      </UiButton>
    </UiEmptyState>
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
  gap: var(--space-4);
  justify-items: start;
}

.card[tabindex] {
  scroll-margin-top: calc(var(--header-h) + var(--space-3));
}

.card :deep(.field) {
  margin: 0;
}

fieldset {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 9rem), 1fr));
  gap: var(--space-2);
  width: 100%;
  min-width: 0;
  margin: 0;
  padding: 0;
  border: 0;
}

.option {
  display: flex;
  gap: var(--space-2);
  align-items: center;
  min-height: 2.75rem;
  padding: var(--space-2) var(--space-3);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-md);
  cursor: pointer;
}

.option.on {
  border-color: var(--accent);
}

iframe {
  width: 100%;
  height: min(44rem, 75vh);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-md);
  background: var(--surface-2);
}

.muted {
  margin: 0;
  color: var(--muted);
  font-size: var(--text-sm);
}

ul {
  padding-left: var(--space-5);
}

.note {
  width: 100%;
  padding: var(--space-3);
  border-radius: var(--radius-md);
  background: var(--surface-2);
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
  align-items: center;
}
</style>
