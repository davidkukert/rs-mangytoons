<script setup lang="ts">
import { ExternalLink } from 'lucide-vue-next'
import { SET_WORK_SOURCE, WORK_SOURCES } from '~/graphql/operations'
import { SOURCE_INFO, type SourceSetting } from '~/utils/sources'

/** Public catalogs the data of a work can come from, each with its own rules. */
useHead({ title: 'Fontes de dados — Mangytoons Admin' })
const api = useApi()
const state = useAsync(async () => (await api.request<{ workSources: SourceSetting[] }>(WORK_SOURCES)).workSources)
const busy = ref<string | null>(null)
async function toggle(s: SourceSetting) {
  const on = !s.enabled
  const { name } = SOURCE_INFO[s.source]
  busy.value = s.source
  if (await withFeedback(() => api.request(SET_WORK_SOURCE, { s: s.source, e: on }), `${name} ${on ? 'ligada' : 'desligada'}.`)) await state.refresh()
  busy.value = null
}
</script>

<template>
  <div>
    <h1>Fontes de dados</h1>
    <p class="muted">
      Bases públicas que preenchem os dados de uma obra em “Nova obra”. Só as ligadas aparecem na escolha. Leia as regras de cada uma antes de ligar: elas podem mudar.
    </p>
    <StateBlock
      :pending="state.pending.value && !state.data.value"
      :error="state.data.value ? null : state.error.value"
      @retry="state.refresh"
    >
      <div class="cards">
        <section
          v-for="s in state.data.value"
          :key="s.source"
          class="card"
          :aria-labelledby="`h-${s.source}`"
        >
          <h2 :id="`h-${s.source}`">
            {{ SOURCE_INFO[s.source].name }}
            <UiBadge :tone="s.enabled ? 'ok' : 'neutral'">
              {{ s.enabled ? 'Ligada' : 'Desligada' }}
            </UiBadge>
          </h2>
          <ul>
            <li
              v-for="r in SOURCE_INFO[s.source].rules"
              :key="r"
            >
              {{ r }}
            </li>
          </ul>
          <a
            :href="SOURCE_INFO[s.source].terms"
            target="_blank"
            rel="noopener noreferrer"
          >
            Regras de {{ SOURCE_INFO[s.source].name }}
            <ExternalLink
              :size="14"
              aria-hidden="true"
            /><span class="sr-only"> (abre em outra aba)</span>
          </a>
          <UiButton
            size="sm"
            :variant="s.enabled ? 'secondary' : 'primary'"
            :loading="busy === s.source"
            @click="toggle(s)"
          >
            {{ s.enabled ? 'Desligar' : 'Ligar' }} {{ SOURCE_INFO[s.source].name }}
          </UiButton>
        </section>
      </div>
    </StateBlock>
  </div>
</template>

<style scoped>
.cards {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 20rem), 1fr));
  gap: var(--space-4);
}

.card {
  display: grid;
  gap: var(--space-3);
  align-content: start;
  justify-items: start;
}

h2 {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  align-items: center;
  margin: 0;
  font-size: var(--text-lg);
}

ul {
  display: grid;
  gap: var(--space-2);
  margin: 0;
  padding-left: var(--space-5);
  overflow-wrap: anywhere;
}
</style>
