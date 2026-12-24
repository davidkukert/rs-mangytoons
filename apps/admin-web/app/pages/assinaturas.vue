<script setup lang="ts">
import { Coins, Gift, Receipt, Settings, Tag } from 'lucide-vue-next'

/** What the site sells or asks for: turning it on, sales, prices and courtesies. */
useHead({ title: 'Vendas e doações — Mangytoons Admin' })
const route = useRoute()
const router = useRouter()
const { parts, refresh } = useSiteParts()
const loaded = useAsync(refresh)
const ALL: UiTab[] = [
  { value: 'vendas', label: 'Vendas', icon: Receipt },
  { value: 'planos', label: 'Planos', icon: Tag },
  { value: 'moedas', label: 'Moedas', icon: Coins },
  { value: 'cortesias', label: 'Cortesias', icon: Gift },
  { value: 'configuracao', label: 'Configuração', icon: Settings },
]
/** With the sales off, only what turns them on. */
const tabs = computed(() => (parts.value?.sales ? ALL : ALL.filter(t => t.value === 'configuracao')))
const tab = computed({
  get: () => tabs.value.find(t => t.value === route.query.aba)?.value ?? tabs.value[0]!.value,
  set: (aba: string) => void router.replace({ query: aba === 'vendas' ? {} : { aba } }),
})
</script>

<template>
  <div>
    <div class="page-head">
      <h1>Vendas e doações</h1>
    </div>
    <StateBlock
      :pending="!parts && loaded.pending.value"
      :error="parts ? null : loaded.error.value"
      @retry="loaded.refresh"
    >
      <UiTabs
        v-model="tab"
        :tabs="tabs"
        label="Partes das vendas e doações"
      >
        <template #vendas>
          <SalesPanel />
        </template>
        <template #planos>
          <PlansPanel />
        </template>
        <template #moedas>
          <div class="coins">
            <PackagesPanel />
            <ReaderCoins />
            <MostOpened />
          </div>
        </template>
        <template #cortesias>
          <CourtesiesPanel />
        </template>
        <template #configuracao>
          <SellerForm />
        </template>
      </UiTabs>
    </StateBlock>
  </div>
</template>

<style scoped>
.coins {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-8);
}
</style>
