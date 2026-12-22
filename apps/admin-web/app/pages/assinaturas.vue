<script setup lang="ts">
import { Gift, Receipt, Settings, Tag } from 'lucide-vue-next'

/** Paid access: sales, prices, courtesies and who sells. */
useHead({ title: 'Assinaturas — Mangytoons Admin' })
const route = useRoute()
const router = useRouter()
const TABS: UiTab[] = [
  { value: 'vendas', label: 'Vendas', icon: Receipt },
  { value: 'planos', label: 'Planos', icon: Tag },
  { value: 'cortesias', label: 'Cortesias', icon: Gift },
  { value: 'configuracao', label: 'Configuração', icon: Settings },
]
const tab = computed({
  get: () => TABS.find(t => t.value === route.query.aba)?.value ?? 'vendas',
  set: (aba: string) => void router.replace({ query: aba === 'vendas' ? {} : { aba } }),
})
</script>

<template>
  <div>
    <div class="page-head">
      <h1>Assinaturas</h1>
    </div>
    <UiTabs
      v-model="tab"
      :tabs="TABS"
      label="Partes das assinaturas"
    >
      <template #vendas>
        <SalesPanel />
      </template>
      <template #planos>
        <PlansPanel />
      </template>
      <template #cortesias>
        <CourtesiesPanel />
      </template>
      <template #configuracao>
        <SellerForm />
      </template>
    </UiTabs>
  </div>
</template>
