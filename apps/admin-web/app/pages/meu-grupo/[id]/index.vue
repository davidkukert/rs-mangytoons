<script setup lang="ts">
import { BookOpen, ChartColumn, FileText, Users } from 'lucide-vue-next'
import { GROUP, GROUP_LIMITS } from '~/graphql/operations'
import { megabytes, type GroupFull, type GroupLimits } from '~/utils/groups'

const mine = useMyGroup()
useHead({ title: `${mine.name} — Mangytoons Admin` })
useTrail(() => [{ label: mine.name }])
const tab = ref<string>('obras')
const TABS: UiTab[] = [
  { value: 'obras', label: 'Obras', icon: BookOpen },
  { value: 'equipe', label: 'Equipe', icon: Users },
  { value: 'leituras', label: 'Leituras', icon: ChartColumn },
  ...(mine.leader ? [{ value: 'pagina', label: 'Página', icon: FileText }] : []),
]
const detail = useAsync(async () => (await useApi().request<{ group: GroupFull }>(GROUP, { id: mine.id })).group, { immediate: mine.leader })
const limits = useAsync(async () => (await useApi().request<{ group: { limits: GroupLimits } }>(GROUP_LIMITS, { id: mine.id })).group.limits)
</script>

<template>
  <div>
    <h1>{{ mine.name }}</h1>
    <UiTabs
      v-model="tab"
      :tabs="TABS"
      label="Seções do grupo"
    >
      <template #obras>
        <div class="works">
          <p
            v-if="limits.data.value"
            class="muted"
          >
            Espaço usado: {{ megabytes(limits.data.value.usedMegabytes) }} de {{ megabytes(limits.data.value.maxMegabytes) }} ·
            capítulos nas últimas 24 horas: {{ limits.data.value.chaptersToday }} de {{ limits.data.value.maxChaptersDay }}.
            {{ limits.data.value.trusted ? 'O grupo publica sem revisão.' : 'A equipe do site revisa cada capítulo antes de publicar.' }}
          </p>
          <GroupWorks :group-id="mine.id" />
          <GroupSuggestions :group-id="mine.id" />
        </div>
      </template>
      <template #equipe>
        <GroupTeam
          :group-id="mine.id"
          :leader="mine.leader"
        />
      </template>
      <template #leituras>
        <GroupStats :group-id="mine.id" />
      </template>
      <template #pagina>
        <StateBlock
          :pending="detail.pending.value && !detail.data.value"
          :error="detail.data.value ? null : detail.error.value"
          @retry="detail.refresh"
        >
          <GroupPage
            v-if="detail.data.value"
            :group="detail.data.value"
            leader
            @update:group="detail.data.value = $event"
          />
        </StateBlock>
      </template>
    </UiTabs>
  </div>
</template>

<style scoped>
.works {
  display: grid;
  gap: var(--space-5);
}

.works p {
  margin: 0;
}
</style>
