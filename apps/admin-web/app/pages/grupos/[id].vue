<script setup lang="ts">
import { GROUP } from '~/graphql/operations'
import { GROUP_STATUS, type GroupFull } from '~/utils/groups'

const id = String(useRoute().params.id)
const detail = useAsync(async () => (await useApi().request<{ group: GroupFull | null }>(GROUP, { id })).group)
const group = computed(() => detail.data.value ?? null)
useHead(() => ({ title: `${group.value?.name ?? 'Grupo'} — Mangytoons Admin` }))
useTrail(() => [{ label: group.value?.name ?? '' }])
const changing = ref(false)
</script>

<template>
  <StateBlock
    :pending="detail.pending.value && !group"
    :error="detail.error.value"
    :empty="!detail.pending.value && !group"
    empty-text="Grupo não encontrado."
    @retry="detail.refresh"
  >
    <div
      v-if="group"
      class="group"
    >
      <div class="page-head">
        <div>
          <h1>{{ group.name }}</h1>
          <p class="muted facts">
            <UiBadge :tone="GROUP_STATUS[group.status].tone">
              {{ GROUP_STATUS[group.status].label }}
            </UiBadge>
            {{ group.workCount }} obra(s) · {{ group.chapterCount }} capítulo(s) no ar{{ group.takedowns ? ` · ${group.takedowns} retirada(s) por direitos autorais em um ano` : '' }}
          </p>
        </div>
        <UiButton @click="changing = true">
          Mudar a situação
        </UiButton>
      </div>
      <p
        v-if="group.statusNote"
        class="alert"
      >
        Motivo da situação atual: {{ group.statusNote }}
      </p>
      <GroupPage
        :group="group"
        @update:group="detail.data.value = $event"
      />
      <GroupWorks
        class="card"
        :group-id="id"
        manage
      />
      <GroupLimitsForm
        class="card"
        :group-id="id"
      />
      <GroupTeam
        class="card"
        :group-id="id"
      />
      <GroupStats
        class="card"
        :group-id="id"
      />
      <GroupStatusDialog
        v-model:open="changing"
        :group="group"
        @changed="detail.data.value = $event"
      />
    </div>
  </StateBlock>
</template>

<style scoped>
.group {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-4);
}

.group > * {
  margin: 0;
}

.facts {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  align-items: center;
  margin: 0;
}
</style>
