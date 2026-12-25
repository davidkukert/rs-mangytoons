<script setup lang="ts">
import { Megaphone, Plus, Power } from 'lucide-vue-next'
import { ADS, DELETE_AD, SET_AD_PAUSED, SET_ADS_ENABLED } from '~/graphql/operations'
import { AD_POSITIONS, AD_STATE, adState, type AdRow } from '~/utils/ads'

/** Ads sold by the site itself. */
useHead({ title: 'Anúncios — Mangytoons Admin' })
const api = useApi()
const { confirm } = useConfirm()
const { data, pending, error, refresh } = useAsync(() => api.request<{ adsEnabled: boolean, ads: AdRow[] }>(ADS))
const rows = computed(() => data.value?.ads ?? [])

const COLUMNS: UiColumn[] = [
  { key: 'ad', label: 'Anúncio', block: true },
  { key: 'state', label: 'Situação' },
  { key: 'positions', label: 'Onde aparece' },
  { key: 'period', label: 'Período' },
  { key: 'views', label: 'Exibições', align: 'end' },
  { key: 'clicks', label: 'Cliques', align: 'end' },
  { key: 'actions', label: 'Ações', hideLabel: true, align: 'end' },
]

const open = ref(false)
const resultsOpen = ref(false)
const resultsOf = ref<AdRow | null>(null)
function showResults(a: AdRow) {
  resultsOf.value = a
  resultsOpen.value = true
}
const editing = ref<AdRow | null>(null)
function edit(a: AdRow | null) {
  editing.value = a
  open.value = true
}

const busy = ref(false)
async function toggleAll() {
  const on = !data.value!.adsEnabled
  if (!on && !await confirm({ title: 'Desligar todos os anúncios?', message: 'Nenhum anúncio aparece no site até você ligar de novo. Os cadastros continuam aqui.', confirmLabel: 'Desligar todos', danger: true })) return
  if (on && !await confirm({ title: 'Ligar os anúncios?', message: 'Os termos do site prometem avisar antes de uma mudança importante. Antes de ligar, peça a um advogado para aprovar o texto e publique um aviso na Vitrine.', confirmLabel: 'Ligar' })) return
  busy.value = true
  if (await withFeedback(() => api.request(SET_ADS_ENABLED, { e: on }), on ? 'Anúncios ligados.' : 'Todos os anúncios desligados.')) await refresh()
  busy.value = false
}
async function pause(a: AdRow) {
  if (await withFeedback(() => api.request(SET_AD_PAUSED, { id: a.id, p: !a.isPaused }), a.isPaused ? 'Anúncio de volta.' : 'Anúncio pausado.')) await refresh()
}
async function remove(a: AdRow) {
  if (!await confirm({ title: 'Excluir o anúncio?', message: `O anúncio de “${a.advertiser}” sai do site e desta lista, com as imagens e os resultados. Para guardar, pause.`, confirmLabel: 'Excluir', danger: true })) return
  if (await withFeedback(() => api.request(DELETE_AD, { id: a.id }), 'Anúncio excluído.')) await refresh()
}
</script>

<template>
  <div>
    <div class="page-head">
      <h1>Anúncios</h1>
      <div class="row-actions">
        <UiButton
          v-if="data"
          :icon="Power"
          :loading="busy"
          @click="toggleAll"
        >
          {{ data.adsEnabled ? 'Desligar todos' : 'Ligar anúncios' }}
        </UiButton>
        <UiButton
          variant="primary"
          :icon="Plus"
          @click="edit(null)"
        >
          Novo anúncio
        </UiButton>
      </div>
    </div>
    <p class="muted lead">
      Sempre com a etiqueta “Publicidade”, e nunca entre as páginas de um capítulo. A escolha usa só o lugar e o gênero da obra, nunca o perfil de quem lê.
    </p>
    <p
      v-if="data && !data.adsEnabled"
      class="alert alert-warn"
      role="status"
    >
      Os anúncios estão desligados: nenhum aparece no site.
    </p>
    <StateBlock
      :pending="pending && !data"
      :error="data ? null : error"
      @retry="refresh"
    >
      <UiDataTable
        :columns="COLUMNS"
        :rows="rows"
        :row-key="a => a.id"
        :density-toggle="false"
        label="Anúncios"
        empty-title="Nenhum anúncio ainda"
        empty-description="Cadastre um anúncio próprio, vendido por você ou de um programa de afiliados."
        :empty-icon="Megaphone"
      >
        <template #cell-ad="{ row }">
          <span class="ad">
            <img
              v-if="row.image"
              :src="row.image.url"
              :width="row.image.width"
              :height="row.image.height"
              alt=""
              loading="lazy"
            >
            <span>
              <strong>{{ row.advertiser }}</strong>
              <span class="muted">{{ row.altText }}</span>
            </span>
          </span>
        </template>
        <template #cell-state="{ row }">
          <UiBadge :tone="AD_STATE[adState(row)].tone">
            {{ AD_STATE[adState(row)].label }}
          </UiBadge>
        </template>
        <template #cell-positions="{ row }">
          {{ row.positions.map(p => AD_POSITIONS[p]).join(', ') }}
          <span class="muted">· peso {{ row.weight }}</span>
        </template>
        <template #cell-period="{ row }">
          {{ formatDateTime(row.startsAt) }} – {{ row.endsAt ? formatDateTime(row.endsAt) : 'sem fim' }}
        </template>
        <template #cell-views="{ row }">
          {{ row.views.toLocaleString('pt-BR') }}
        </template>
        <template #cell-clicks="{ row }">
          {{ row.clicks.toLocaleString('pt-BR') }}
        </template>
        <template #cell-actions="{ row }">
          <span class="row-actions">
            <UiButton
              size="sm"
              variant="ghost"
              @click="showResults(row)"
            >
              Resultados<span class="sr-only">: {{ row.advertiser }}</span>
            </UiButton>
            <UiButton
              v-if="adState(row) !== 'ended'"
              size="sm"
              variant="ghost"
              @click="pause(row)"
            >
              {{ row.isPaused ? 'Retomar' : 'Pausar' }}<span class="sr-only">: {{ row.advertiser }}</span>
            </UiButton>
            <UiButton
              size="sm"
              variant="ghost"
              @click="edit(row)"
            >
              Editar<span class="sr-only">: {{ row.advertiser }}</span>
            </UiButton>
            <UiButton
              size="sm"
              variant="danger"
              @click="remove(row)"
            >
              Excluir<span class="sr-only">: {{ row.advertiser }}</span>
            </UiButton>
          </span>
        </template>
      </UiDataTable>
    </StateBlock>
    <AdsterraPanel />
    <AdNetworkPanel />
    <AdResults
      v-model:open="resultsOpen"
      :ad="resultsOf"
    />
    <AdDialog
      v-model:open="open"
      :ad="editing"
      @saved="refresh"
    />
  </div>
</template>

<style scoped>
.lead {
  max-width: 70ch;
}

.ad {
  min-width: 11rem;
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
  align-items: center;
}

.ad img {
  width: 8rem;
  height: auto;
  border-radius: var(--radius-sm);
}

.ad > span {
  display: grid;
  flex: 1 1 10rem;
  min-width: 0;
  overflow-wrap: anywhere;
}
</style>
