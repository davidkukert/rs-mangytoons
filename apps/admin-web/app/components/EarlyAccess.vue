<script setup lang="ts">
import { EARLY_ACCESS, FREE_CHAPTER, SET_EARLY_ACCESS } from '~/graphql/operations'

/** New chapters of the work first for subscribers, for some days. */
const props = defineProps<{ workId: string, chapters: { id: string, displayNumber: string, freeAt: string | null }[] }>()
const emit = defineEmits<{ changed: [] }>()
const api = useApi()
const { confirm } = useConfirm()

const saved = useAsync(async () => (await api.request<{ earlyAccess: number | null }>(EARLY_ACCESS, { id: props.workId })).earlyAccess)
const days = ref('7')
const authorized = ref(false)
watch(saved.data, (d) => {
  if (d) days.value = String(d)
})
const held = computed(() => props.chapters.filter(c => c.freeAt))
const busy = ref(false)
async function run(fn: () => Promise<unknown>, done: string) {
  busy.value = true
  if (await withFeedback(fn, done)) {
    await saved.refresh()
    emit('changed')
  }
  busy.value = false
}
const save = () => run(() => api.request(SET_EARLY_ACCESS, { id: props.workId, d: Number(days.value), a: authorized.value }), 'Acesso antecipado salvo.')
async function off() {
  const ok = !held.value.length || await confirm({ title: 'Desligar o acesso antecipado?', message: 'Os capítulos que ainda são só de assinantes ficam grátis agora.', confirmLabel: 'Desligar' })
  if (ok) await run(() => api.request(SET_EARLY_ACCESS, { id: props.workId, d: null, a: false }), 'Acesso antecipado desligado.')
}
async function free(c: { id: string, displayNumber: string }) {
  const ok = await confirm({ title: `Liberar o capítulo ${c.displayNumber}?`, message: 'Todos poderão ler agora. Não dá para voltar atrás.', confirmLabel: 'Liberar para todos' })
  if (ok) await run(() => api.request(FREE_CHAPTER, { id: c.id }), 'Capítulo liberado para todos.')
}
</script>

<template>
  <section
    class="card block early"
    aria-labelledby="h-antecipado"
  >
    <h2 id="h-antecipado">
      Acesso antecipado
      <UiBadge :tone="saved.data.value ? 'ok' : 'neutral'">
        {{ saved.data.value ? `${saved.data.value} ${saved.data.value === 1 ? 'dia' : 'dias'}` : 'Desligado' }}
      </UiBadge>
    </h2>
    <p class="muted">
      Capítulos publicados daqui em diante ficam só para assinantes por alguns dias e depois são grátis para todos. Só vale enquanto as assinaturas estão à venda.
    </p>
    <form @submit.prevent="save">
      <div class="field">
        <label for="antecipado-dias">Dias só para assinantes</label>
        <input
          id="antecipado-dias"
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
      </div>
    </form>
    <ul v-if="held.length">
      <li
        v-for="c in held"
        :key="c.id"
      >
        <span>Capítulo {{ c.displayNumber }}: grátis em {{ formatDateTime(c.freeAt) }}</span>
        <UiButton
          size="sm"
          :disabled="busy"
          :aria-label="`Liberar o capítulo ${c.displayNumber} para todos`"
          @click="free(c)"
        >
          Liberar para todos
        </UiButton>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.early,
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
