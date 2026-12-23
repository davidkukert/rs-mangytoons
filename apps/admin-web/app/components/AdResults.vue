<script setup lang="ts">
import { Download } from 'lucide-vue-next'
import { AD_DAYS } from '~/graphql/operations'
import { AD_POSITIONS, adDaysCsv, byDay, byPosition, clickRate, sumOf, type AdDay, type AdRow } from '~/utils/ads'

/** How many times an ad was seen and clicked, by day and by place. */
const props = defineProps<{ ad: AdRow | null }>()
const open = defineModel<boolean>('open', { required: true })
const api = useApi()

const days = ref(30)
const { data, pending, error, refresh } = useAsync(async () => {
  if (!props.ad) return []
  return (await api.request<{ adDays: AdDay[] }>(AD_DAYS, { id: props.ad.id, d: days.value })).adDays
}, { immediate: false })
watch([open, days], ([o]) => {
  if (o) void refresh()
})

const total = computed(() => sumOf(data.value ?? []))
const TABLES = computed(() => [
  { title: 'Por lugar', first: 'Lugar', rows: byPosition(data.value ?? []).map(r => ({ ...r, name: AD_POSITIONS[r.position] })) },
  { title: 'Por dia', first: 'Dia', rows: byDay(data.value ?? []).map(r => ({ ...r, name: r.day.split('-').reverse().join('/') })).reverse() },
])
const number = (n: number) => n.toLocaleString('pt-BR')

function download() {
  const url = URL.createObjectURL(new Blob([adDaysCsv(data.value ?? [])], { type: 'text/csv;charset=utf-8' }))
  Object.assign(document.createElement('a'), { href: url, download: `anuncio-${days.value}-dias.csv` }).click()
  setTimeout(() => URL.revokeObjectURL(url), 10_000)
}
</script>

<template>
  <UiDialog
    v-model:open="open"
    :title="`Resultados: ${ad?.advertiser ?? ''}`"
    description="Uma exibição conta quando metade do anúncio fica um segundo na tela. São só somas: nada diz quem viu ou clicou."
    size="lg"
  >
    <div class="top">
      <label :for="`p-${ad?.id}`">Período</label>
      <select
        :id="`p-${ad?.id}`"
        v-model.number="days"
        class="input"
      >
        <option :value="7">
          Últimos 7 dias
        </option>
        <option :value="30">
          Últimos 30 dias
        </option>
        <option :value="90">
          Últimos 90 dias
        </option>
        <option :value="366">
          Último ano
        </option>
      </select>
      <UiButton
        :icon="Download"
        :disabled="!data?.length"
        @click="download"
      >
        Baixar CSV
      </UiButton>
    </div>
    <StateBlock
      :pending="pending && !data"
      :error="error"
      @retry="refresh"
    >
      <p v-if="!data?.length">
        Nenhuma exibição neste período.
      </p>
      <template v-else>
        <dl>
          <div>
            <dt>Exibições</dt>
            <dd>{{ number(total.views) }}</dd>
          </div>
          <div>
            <dt>Cliques</dt>
            <dd>{{ number(total.clicks) }}</dd>
          </div>
          <div>
            <dt>Taxa de cliques</dt>
            <dd>{{ clickRate(total) }}</dd>
          </div>
        </dl>
        <table
          v-for="t in TABLES"
          :key="t.title"
        >
          <caption>{{ t.title }}</caption>
          <thead>
            <tr>
              <th scope="col">
                {{ t.first }}
              </th>
              <th scope="col">
                Exibições
              </th>
              <th scope="col">
                Cliques
              </th>
            </tr>
          </thead>
          <tbody>
            <tr
              v-for="r in t.rows"
              :key="r.name"
            >
              <th scope="row">
                {{ r.name }}
              </th>
              <td>{{ number(r.views) }}</td>
              <td>{{ number(r.clicks) }}</td>
            </tr>
          </tbody>
        </table>
      </template>
    </StateBlock>
    <template #footer>
      <UiButton @click="open = false">
        Fechar
      </UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.top {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  align-items: center;
  margin-bottom: var(--space-4);
}

.top .input {
  width: auto;
}

dl {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3) var(--space-8);
  margin: 0 0 var(--space-4);
}

dt {
  color: var(--muted);
  font-size: var(--text-sm);
}

dd {
  margin: 0;
  font-weight: var(--weight-bold);
  font-size: var(--text-2xl);
}

table {
  width: 100%;
  margin-bottom: var(--space-4);
  border-collapse: collapse;
  font-variant-numeric: tabular-nums;
}

caption {
  padding-bottom: var(--space-1);
  font-weight: 600;
  text-align: left;
}

th,
td {
  padding: var(--space-2);
  border-bottom: var(--border-width) solid var(--border);
  text-align: right;
}

th:first-child {
  padding-left: 0;
  font-weight: inherit;
  text-align: left;
}
</style>
