<script setup lang="ts">
import { LibraryBig, Megaphone, Star } from 'lucide-vue-next'

useHead({ title: 'Vitrine — Mangytoons Admin' })
const route = useRoute()
const router = useRouter()

const TABS: UiTab[] = [
  { value: 'destaques', label: 'Destaques', icon: Star },
  { value: 'colecoes', label: 'Coleções', icon: LibraryBig },
  { value: 'avisos', label: 'Avisos', icon: Megaphone },
]
const tab = computed({
  get: () => TABS.find(t => t.value === route.query.aba)?.value ?? 'destaques',
  set: (aba: string) => void router.replace({ query: aba === 'destaques' ? {} : { aba } }),
})
</script>

<template>
  <div>
    <div class="page-head">
      <h1>Vitrine</h1>
    </div>
    <UiTabs
      v-model="tab"
      :tabs="TABS"
      label="Partes da vitrine"
    >
      <template #destaques>
        <FeaturedPanel />
      </template>
      <template #colecoes>
        <CollectionsPanel />
      </template>
      <template #avisos>
        <AnnouncementsPanel />
      </template>
    </UiTabs>
  </div>
</template>
