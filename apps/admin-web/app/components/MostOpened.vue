<script setup lang="ts">
import { LockKeyholeOpen } from 'lucide-vue-next'
import { MOST_OPENED } from '~/graphql/operations'

/** Chapters most opened with coins in the last 30 days. */
interface Opened { chapterId: string, workId: string, workTitle: string, displayNumber: string, times: number, coins: number }
const api = useApi()
const list = useAsync(async () => (await api.request<{ mostOpenedChapters: Opened[] }>(MOST_OPENED)).mostOpenedChapters)
const COLUMNS: UiColumn[] = [
  { key: 'chapter', label: 'Capítulo' },
  { key: 'times', label: 'Vezes' },
  { key: 'coins', label: 'Moedas' },
]
</script>

<template>
  <section aria-labelledby="h-liberados">
    <h2 id="h-liberados">
      Mais liberados em 30 dias
    </h2>
    <StateBlock
      :error="list.data.value ? null : list.error.value"
      @retry="list.refresh"
    >
      <UiDataTable
        :columns="COLUMNS"
        :rows="list.data.value ?? []"
        :row-key="c => c.chapterId"
        :loading="list.pending.value"
        :density-toggle="false"
        label="Capítulos mais liberados"
        empty-title="Nenhum capítulo liberado com moedas ainda."
        :empty-icon="LockKeyholeOpen"
      >
        <template #cell-chapter="{ row }">
          <NuxtLink :to="`/obras/${row.workId}`">{{ row.workTitle }}</NuxtLink> · Capítulo {{ row.displayNumber }}
        </template>
      </UiDataTable>
    </StateBlock>
  </section>
</template>
