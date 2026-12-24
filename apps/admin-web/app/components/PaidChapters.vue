<script setup lang="ts">
import { FREE_CHAPTER, HOLD_CHAPTERS, PAID_CHAPTERS, SET_PAID_CHAPTERS } from '~/graphql/operations'

/** How the chapters of the work are sold: to subscribers, or also for coins. */
const props = defineProps<{ workId: string, chapters: { id: string, displayNumber: string, paid: boolean, freeAt: string | null, publicationStatus: string }[] }>()
const emit = defineEmits<{ changed: [] }>()
const api = useApi()
const { confirm } = useConfirm()

interface Paid { days: number | null, coins: number | null }
const saved = useAsync(async () => (await api.request<{ paidChapters: Paid | null }>(PAID_CHAPTERS, { id: props.workId })).paidChapters)
const becomesFree = ref(true)
const days = ref('7')
const forCoins = ref(false)
const price = ref('10')
const authorized = ref(false)
watch(saved.data, (p) => {
  if (!p) return
  becomesFree.value = p.days !== null
  forCoins.value = p.coins !== null
  if (p.days) days.value = String(p.days)
  if (p.coins) price.value = String(p.coins)
})
const summary = computed(() => {
  const p = saved.data.value
  if (!p) return 'Desligado'
  return `${p.coins ? coins(p.coins) : 'Só assinantes'} · ${p.days ? `grátis em ${p.days} ${p.days === 1 ? 'dia' : 'dias'}` : 'sem data para ficar grátis'}`
})
const held = computed(() => props.chapters.filter(c => c.paid))
const free = computed(() => props.chapters.filter(c => !c.paid && c.publicationStatus === 'PUBLISHED'))
const busy = ref(false)
async function run(fn: () => Promise<unknown>, done: string) {
  busy.value = true
  const ok = await withFeedback(fn, done)
  if (ok) {
    await saved.refresh()
    emit('changed')
  }
  busy.value = false
  return ok
}
const save = () => run(() => api.request(SET_PAID_CHAPTERS, { id: props.workId, i: {
  days: becomesFree.value ? Number(days.value) : null,
  coins: forCoins.value ? Number(price.value) : null,
  authorized: authorized.value,
} }), 'Capítulos pagos salvos.')
async function off() {
  const ok = !held.value.length || await confirm({ title: 'Desligar os capítulos pagos?', message: 'Os que ainda são pagos ficam grátis agora. As moedas já usadas não voltam.', confirmLabel: 'Desligar' })
  if (ok) await run(() => api.request(SET_PAID_CHAPTERS, { id: props.workId, i: null }), 'Capítulos pagos desligados.')
}
async function release(c: { id: string, displayNumber: string }) {
  const ok = await confirm({ title: `Liberar o capítulo ${c.displayNumber}?`, message: 'Todos poderão ler agora, sem pagar.', confirmLabel: 'Liberar para todos' })
  if (ok) await run(() => api.request(FREE_CHAPTER, { id: c.id }), 'Capítulo liberado para todos.')
}

// ----- chapters that are already out --------------------------------------------
const picking = ref(false)
const chosen = ref<string[]>([])
function pick() {
  chosen.value = []
  picking.value = true
}
async function hold() {
  if (chosen.value.length && await run(() => api.request(HOLD_CHAPTERS, { id: props.workId, c: chosen.value }), 'Capítulos agora são pagos.')) picking.value = false
}
</script>

<template>
  <section
    class="card block paid"
    aria-labelledby="h-pagos"
  >
    <h2 id="h-pagos">
      Capítulos pagos
      <UiBadge :tone="saved.data.value ? 'ok' : 'neutral'">
        {{ summary }}
      </UiBadge>
    </h2>
    <p class="muted">
      Vale para os capítulos publicados daqui em diante, enquanto as vendas estiverem ligadas. Assinantes leem todos. Mudar o preço vale também para os que já são pagos; mudar o prazo, só para os próximos.
    </p>
    <form @submit.prevent="save">
      <label class="check">
        <input
          v-model="forCoins"
          type="checkbox"
        >
        <span>Vender também por moedas</span>
      </label>
      <div
        v-if="forCoins"
        class="field"
      >
        <label for="pagos-moedas">Moedas por capítulo</label>
        <input
          id="pagos-moedas"
          v-model="price"
          class="input small"
          type="number"
          min="1"
          max="10000"
          required
        >
      </div>
      <label class="check">
        <input
          v-model="becomesFree"
          type="checkbox"
        >
        <span>Ficam grátis depois de alguns dias</span>
      </label>
      <div
        v-if="becomesFree"
        class="field"
      >
        <label for="pagos-dias">Dias até ficar grátis</label>
        <input
          id="pagos-dias"
          v-model="days"
          class="input small"
          type="number"
          min="1"
          max="90"
          required
        >
      </div>
      <label class="check">
        <input
          v-model="authorized"
          type="checkbox"
          required
        >
        <span>Confirmo que o titular dos direitos autoriza o uso pago desta obra. Fica registrado na auditoria.</span>
      </label>
      <div class="row-actions">
        <UiButton
          type="submit"
          variant="primary"
          :loading="busy"
        >
          {{ saved.data.value ? 'Salvar' : 'Ligar' }}
        </UiButton>
        <UiButton
          v-if="saved.data.value"
          :loading="busy"
          @click="off"
        >
          Desligar
        </UiButton>
        <UiButton
          v-if="saved.data.value && free.length"
          @click="pick"
        >
          Tornar pagos os já publicados
        </UiButton>
      </div>
    </form>
    <ul v-if="held.length">
      <li
        v-for="c in held"
        :key="c.id"
      >
        <span>Capítulo {{ c.displayNumber }}: {{ c.freeAt ? `grátis em ${formatDateTime(c.freeAt)}` : 'sem data para ficar grátis' }}</span>
        <UiButton
          size="sm"
          :disabled="busy"
          :aria-label="`Liberar o capítulo ${c.displayNumber} para todos`"
          @click="release(c)"
        >
          Liberar para todos
        </UiButton>
      </li>
    </ul>

    <UiDialog
      v-model:open="picking"
      title="Tornar pagos capítulos já publicados"
      size="sm"
    >
      <p>
        Eles seguem as regras salvas acima. Quem já tinha começado a ler um deles continua lendo sem pagar.
      </p>
      <fieldset class="picks">
        <legend class="sr-only">
          Capítulos
        </legend>
        <label
          v-for="c in free"
          :key="c.id"
          class="check"
        >
          <input
            v-model="chosen"
            type="checkbox"
            :value="c.id"
          >
          <span>Capítulo {{ c.displayNumber }}</span>
        </label>
      </fieldset>
      <template #footer>
        <UiButton
          variant="ghost"
          @click="picking = false"
        >
          Cancelar
        </UiButton>
        <UiButton
          variant="primary"
          :loading="busy"
          :disabled="!chosen.length"
          @click="hold"
        >
          {{ chosen.length ? `Tornar pagos (${chosen.length})` : 'Tornar pagos' }}
        </UiButton>
      </template>
    </UiDialog>
  </section>
</template>

<style scoped>
.paid,
form {
  display: grid;
  gap: var(--space-3);
  justify-items: start;
}

h2 {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  align-items: center;
}

h2,
p,
.field {
  margin: 0;
}

.check {
  display: flex;
  gap: var(--space-2);
  align-items: baseline;
}

.picks {
  display: grid;
  gap: var(--space-2);
  max-height: 50vh;
  margin: 0;
  padding: var(--space-3) 0 0;
  overflow-y: auto;
  border: 0;
}

ul {
  display: grid;
  gap: var(--space-2);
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
</style>
