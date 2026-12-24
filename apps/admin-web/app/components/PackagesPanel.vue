<script setup lang="ts">
import { Coins } from 'lucide-vue-next'
import { COIN_PACKAGES, SAVE_COIN_PACKAGE } from '~/graphql/operations'

interface CoinPackage { id: string, name: string, coins: number, priceCents: number, isActive: boolean }
const api = useApi()
const packages = useAsync(async () => (await api.request<{ coinPackages: CoinPackage[] }>(COIN_PACKAGES)).coinPackages)
const COLUMNS: UiColumn[] = [
  { key: 'name', label: 'Nome' },
  { key: 'coins', label: 'Moedas' },
  { key: 'price', label: 'Preço' },
  { key: 'state', label: 'Situação' },
  { key: 'actions', label: 'Ações' },
]
const open = ref(false)
const form = reactive({ id: null as string | null, name: '', coins: '100', price: '', isActive: true })
const tried = ref(false)
const cents = computed(() => parseMoney(form.price))
const priceError = computed(() => (tried.value && (cents.value === null || cents.value < 100) ? 'Digite um preço de pelo menos R$ 1,00, como 9,90.' : undefined))
function edit(p?: CoinPackage) {
  Object.assign(form, p
    ? { id: p.id, name: p.name, coins: String(p.coins), price: (p.priceCents / 100).toFixed(2).replace('.', ','), isActive: p.isActive }
    : { id: null, name: '', coins: '100', price: '', isActive: true })
  tried.value = false
  open.value = true
}
const busy = ref(false)
async function save() {
  tried.value = true
  if (priceError.value || busy.value) return
  busy.value = true
  const i = { id: form.id, name: form.name, coins: Number(form.coins), priceCents: cents.value, isActive: form.isActive }
  if (await withFeedback(() => api.request(SAVE_COIN_PACKAGE, { i }), 'Pacote salvo.')) {
    open.value = false
    await packages.refresh()
  }
  busy.value = false
}
</script>

<template>
  <section
    class="packages"
    aria-labelledby="h-pacotes"
  >
    <div class="row spread">
      <h2 id="h-pacotes">
        Pacotes
      </h2>
      <p class="muted">
        Mudar um pacote não altera o que já foi vendido.
      </p>
      <UiButton
        variant="primary"
        @click="edit()"
      >
        Novo pacote
      </UiButton>
    </div>
    <StateBlock
      :error="packages.data.value ? null : packages.error.value"
      @retry="packages.refresh"
    >
      <UiDataTable
        :columns="COLUMNS"
        :rows="packages.data.value ?? []"
        :row-key="p => p.id"
        :loading="packages.pending.value"
        :density-toggle="false"
        label="Pacotes de moedas"
        empty-title="Nenhum pacote ainda."
        empty-description="Crie pelo menos um para vender moedas."
        :empty-icon="Coins"
      >
        <template #cell-price="{ row }">
          {{ money(row.priceCents) }}
        </template>
        <template #cell-state="{ row }">
          <UiBadge :tone="row.isActive ? 'ok' : 'neutral'">
            {{ row.isActive ? 'À venda' : 'Fora de venda' }}
          </UiBadge>
        </template>
        <template #cell-actions="{ row }">
          <UiButton
            size="sm"
            :aria-label="`Editar o pacote ${row.name}`"
            @click="edit(row)"
          >
            Editar
          </UiButton>
        </template>
      </UiDataTable>
    </StateBlock>
    <UiDialog
      v-model:open="open"
      :title="form.id ? 'Editar pacote' : 'Novo pacote'"
      size="sm"
      persistent
    >
      <form
        id="pacote"
        novalidate
        @submit.prevent="save"
      >
        <UiField
          label="Nome"
          hint="O leitor vê: “Pacote pequeno”, “Melhor preço”."
        >
          <UiInput
            v-model="form.name"
            maxlength="60"
          />
        </UiField>
        <UiField label="Moedas">
          <UiInput
            v-model="form.coins"
            type="number"
            min="1"
            max="100000"
          />
        </UiField>
        <UiField
          label="Preço em reais"
          :error="priceError"
        >
          <UiInput
            v-model="form.price"
            inputmode="decimal"
            placeholder="9,90"
          />
        </UiField>
        <label class="check">
          <input
            v-model="form.isActive"
            type="checkbox"
          > À venda
        </label>
      </form>
      <template #footer>
        <UiButton
          variant="ghost"
          @click="open = false"
        >
          Cancelar
        </UiButton>
        <UiButton
          variant="primary"
          type="submit"
          form="pacote"
          :loading="busy"
        >
          Salvar
        </UiButton>
      </template>
    </UiDialog>
  </section>
</template>

<style scoped>
.packages {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-3);
}

h2,
p {
  margin: 0;
}
</style>
