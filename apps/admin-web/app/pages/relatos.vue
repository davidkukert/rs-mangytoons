<script setup lang="ts">
import { Flag, ListOrdered, MessageCircle, ShieldAlert, UserRound } from 'lucide-vue-next'

useHead({ title: 'Relatos — Mangytoons Admin' })
const { can } = useSession()
const { counts } = usePendingCounts()
const tabs = computed<UiTab[]>(() => [
  ...(can('reports.manage') ? [{ value: 'relatos', label: 'Capítulos', icon: Flag, count: counts.value.relatos || undefined }] : []),
  ...(can('comments.moderate')
    ? [
        { value: 'comentarios', label: 'Comentários', icon: MessageCircle, count: counts.value.comentarios || undefined },
        { value: 'listas', label: 'Listas', icon: ListOrdered, count: counts.value.listas || undefined },
        { value: 'perfis', label: 'Perfis', icon: UserRound, count: counts.value.perfis || undefined },
        { value: 'regras', label: 'Regras', icon: ShieldAlert },
      ]
    : []),
])

const route = useRoute()
const router = useRouter()
const tab = computed({
  get: () => tabs.value.find(t => t.value === route.query.aba)?.value ?? tabs.value[0]?.value,
  set: v => void router.replace({ query: { aba: v } }),
})
</script>

<template>
  <div>
    <div class="page-head">
      <h1>Relatos</h1>
    </div>
    <UiTabs
      v-model="tab"
      :tabs="tabs"
      label="Relatos"
    >
      <template #relatos>
        <ChapterReports />
      </template>
      <template #comentarios>
        <CommentQueue />
      </template>
      <template #listas>
        <PublicTextQueue of="lists" />
      </template>
      <template #perfis>
        <PublicTextQueue of="profiles" />
      </template>
      <template #regras>
        <CommentRules />
      </template>
    </UiTabs>
  </div>
</template>
