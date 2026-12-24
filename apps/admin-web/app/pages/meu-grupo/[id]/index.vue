<script setup lang="ts">
import { BookOpen, FileText, Users } from 'lucide-vue-next'
import { GROUP } from '~/graphql/operations'
import type { GroupFull } from '~/utils/groups'

const mine = useMyGroup()
useHead({ title: `${mine.name} — Mangytoons Admin` })
useTrail(() => [{ label: mine.name }])
const tab = ref<string>('obras')
const TABS: UiTab[] = [
  { value: 'obras', label: 'Obras', icon: BookOpen },
  { value: 'equipe', label: 'Equipe', icon: Users },
  ...(mine.leader ? [{ value: 'pagina', label: 'Página', icon: FileText }] : []),
]
const detail = useAsync(async () => (await useApi().request<{ group: GroupFull }>(GROUP, { id: mine.id })).group, { immediate: mine.leader })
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
        <GroupWorks :group-id="mine.id" />
      </template>
      <template #equipe>
        <GroupTeam
          :group-id="mine.id"
          :leader="mine.leader"
        />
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
