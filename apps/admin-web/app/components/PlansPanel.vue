<script setup lang="ts">
import { Tag } from 'lucide-vue-next'
import { PLANS, SAVE_PLAN } from '~/graphql/operations'

interface Plan { id: string, name: string, days: number, priceCents: number, isActive: boolean }
const api = useApi()
const plans = useAsync(async () => (await api.request<{ plans: Plan[] }>(PLANS)).plans)
const COLUMNS: UiColumn[] = [
  { key: 'name', label: 'Nome' },
  { key: 'days', label: 'Dias de acesso' },
  { key: 'price', label: 'Preço' },
  { key: 'state', label: 'Situação' },
  { key: 'actions', label: 'Ações' },
]
const open = ref(false)
const form = reactive({ id: null as string | null, name: '', days: '30', price: '', isActive: true })
const tried = ref(false)
const cents = computed(() => parseMoney(form.price))
const priceError = computed(() => (tried.value && (cents.value === null || cents.value < 100) ? 'Digite um preço de pelo menos R$ 1,00, como 9,90.' : undefined))
function edit(p?: Plan) {
  Object.assign(form, p
    ? { id: p.id, name: p.name, days: String(p.days), price: (p.priceCents / 100).toFixed(2).replace('.', ','), isActive: p.isActive }
    : { id: null, name: '', days: '30', price: '', isActive: true })
  tried.value = false
  open.value = true
}
const busy = ref(false)
async function save() {
  tried.value = true
  if (priceError.value || busy.value) return
  busy.value = true
  const i = { id: form.id, name: form.name, days: Number(form.days), priceCents: cents.value, isActive: form.isActive }
  if (await withFeedback(() => api.request(SAVE_PLAN, { i }), 'Plano salvo.')) {
    open.value = false
    await plans.refresh()
  }
  busy.value = false
}
</script>

<template>
  <div>
    <div class="row spread">
      <p class="muted">
        Mudar um plano não altera o que já foi vendido.
      </p>
      <UiButton
        variant="primary"
        @click="edit()"
      >
        Novo plano
      </UiButton>
    </div>
    <StateBlock
      :error="plans.data.value ? null : plans.error.value"
      @retry="plans.refresh"
    >
      <UiDataTable
        :columns="COLUMNS"
        :rows="plans.data.value ?? []"
        :row-key="p => p.id"
        :loading="plans.pending.value"
        :density-toggle="false"
        label="Planos"
        empty-title="Nenhum plano ainda."
        empty-description="Crie pelo menos um para vender assinaturas."
        :empty-icon="Tag"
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
            :aria-label="`Editar o plano ${row.name}`"
            @click="edit(row)"
          >
            Editar
          </UiButton>
        </template>
      </UiDataTable>
    </StateBlock>
    <UiDialog
      v-model:open="open"
      :title="form.id ? 'Editar plano' : 'Novo plano'"
      size="sm"
      persistent
    >
      <form
        id="plano"
        novalidate
        @submit.prevent="save"
      >
        <UiField
          label="Nome"
          hint="O leitor vê: “30 dias”, “1 ano”."
        >
          <UiInput
            v-model="form.name"
            maxlength="60"
          />
        </UiField>
        <UiField label="Dias de acesso">
          <UiInput
            v-model="form.days"
            type="number"
            min="1"
            max="400"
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
          form="plano"
          :loading="busy"
        >
          Salvar
        </UiButton>
      </template>
    </UiDialog>
  </div>
</template>
