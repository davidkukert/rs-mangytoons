<script setup lang="ts">
import { GROUP_LIMITS, SET_GROUP_LIMITS } from '~/graphql/operations'
import { megabytes, type GroupLimits } from '~/utils/groups'

/** Whether the team of the site looks at what a group sends, and how much it may send. */
const props = defineProps<{ groupId: string }>()
const api = useApi()
const form = reactive({ trusted: false, gb: '5', day: '20' })
function fill(l: GroupLimits) {
  form.trusted = l.trusted
  form.gb = String(Math.round(l.maxMegabytes / 102.4) / 10)
  form.day = String(l.maxChaptersDay)
}
const limits = useAsync(async () => {
  const l = (await api.request<{ group: { limits: GroupLimits } }>(GROUP_LIMITS, { id: props.groupId })).group.limits
  fill(l)
  return l
})
const busy = ref(false)
async function save() {
  busy.value = true
  await withFeedback(async () => {
    const vars = { id: props.groupId, t: form.trusted, mb: Math.round(Number(form.gb) * 1024), n: Number(form.day) }
    limits.data.value = (await api.request<{ setGroupLimits: { limits: GroupLimits } }>(SET_GROUP_LIMITS, vars)).setGroupLimits.limits
    fill(limits.data.value)
  }, 'Revisão e limites salvos.')
  busy.value = false
}
</script>

<template>
  <section aria-labelledby="h-limites">
    <h2 id="h-limites">
      Revisão e limites
    </h2>
    <StateBlock
      :pending="limits.pending.value && !limits.data.value"
      :error="limits.data.value ? null : limits.error.value"
      @retry="limits.refresh"
    >
      <form
        v-if="limits.data.value"
        @submit.prevent="save"
      >
        <label class="check">
          <input
            v-model="form.trusted"
            type="checkbox"
          >
          <span><strong>Grupo de confiança</strong><br>Publica, agenda e despublica os capítulos dele sem revisão.</span>
        </label>
        <div class="toolbar">
          <div class="field">
            <label for="limite-gb">Espaço (GB)</label>
            <input
              id="limite-gb"
              v-model="form.gb"
              class="input"
              type="number"
              min="0.1"
              max="97"
              step="0.1"
              required
            >
          </div>
          <div class="field">
            <label for="limite-dia">Capítulos por dia</label>
            <input
              id="limite-dia"
              v-model="form.day"
              class="input"
              type="number"
              min="1"
              max="500"
              required
            >
          </div>
          <UiButton
            type="submit"
            :loading="busy"
          >
            Salvar limites
          </UiButton>
        </div>
        <p class="muted">
          Usado: {{ megabytes(limits.data.value.usedMegabytes) }} · {{ limits.data.value.chaptersToday }} capítulo(s) nas últimas 24 horas. Páginas apagadas contam até saírem do armazenamento.
        </p>
      </form>
    </StateBlock>
  </section>
</template>

<style scoped>
section,
form {
  display: grid;
  gap: var(--space-3);
}

h2,
p,
.toolbar {
  margin: 0;
}

.check {
  display: flex;
  gap: var(--space-2);
  align-items: baseline;
}
</style>
