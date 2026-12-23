<script setup lang="ts">
import { Download as DownloadIcon } from 'lucide-vue-next'
import { WORK_CHAPTERS } from '~/graphql/operations'
import type { ChapterListItem, Connection } from '~/graphql/types'

/** Puts a range of chapters of the work in the download line. */
const props = defineProps<{ workId: string }>()
const api = useApi()
const toast = useUiToast()
const { has, waiting, add } = useDownloads()
const open = ref(false)
const from = ref(0)
const to = ref(0)
const skipRead = ref(true)
/** more than this fills most phones */
const SUGGESTED = 10

const list = useAsync(async () => {
  const all: ChapterListItem[] = []
  if (!open.value) return all
  let after: string | null = null
  do {
    const { work }: { work: { chapters: Connection<ChapterListItem> } } = await api.request(WORK_CHAPTERS, { id: props.workId, descending: false, after })
    all.push(...work.chapters.nodes)
    after = work.chapters.pageInfo.hasNextPage ? work.chapters.pageInfo.endCursor : null
  } while (after)
  // starts where the person stopped
  const next = all.findIndex(c => !c.readState?.completed && !has(c.id))
  from.value = Math.max(0, next)
  to.value = Math.min(all.length, from.value + SUGGESTED) - 1
  return all
}, { watch: [open] })

const options = computed(() => (list.data.value ?? []).map((c, i) => ({ value: i, label: chapterLabel(c) })))
const chosen = computed(() => (list.data.value ?? []).slice(from.value, to.value + 1)
  .filter(c => !has(c.id) && !waiting.value.some(w => w.id === c.id) && !(skipRead.value && c.readState?.completed)))

function start() {
  const n = chosen.value.length
  add(chosen.value.map(c => ({ id: c.id, label: chapterLabel(c) })))
  open.value = false
  toast.push({ title: n === 1 ? '1 capítulo na fila' : `${n} capítulos na fila`, description: 'Acompanhe em Downloads.', tone: 'ok' })
}
</script>

<template>
  <UiDialog
    v-model:open="open"
    title="Baixar vários capítulos"
    size="sm"
  >
    <template #trigger>
      <button
        class="btn btn-ghost btn-sm"
        type="button"
      >
        <DownloadIcon
          :size="16"
          aria-hidden="true"
        />
        Baixar vários
      </button>
    </template>
    <StateBlock
      :pending="list.pending.value"
      :error="list.error.value"
      @retry="list.refresh"
    >
      <div class="form">
        <UiField label="Do">
          <UiSelect
            v-model="from"
            :options="options"
          />
        </UiField>
        <UiField label="Até o">
          <UiSelect
            v-model="to"
            :options="options"
          />
        </UiField>
        <label class="check">
          <input
            v-model="skipRead"
            type="checkbox"
          >
          Pular os que já li
        </label>
        <p
          class="muted"
          aria-live="polite"
        >
          {{ chosen.length === 0 ? 'Nenhum capítulo a baixar nesta escolha.' : 'Se fechar antes de terminar, a fila continua quando você voltar.' }}
        </p>
      </div>
    </StateBlock>
    <template #footer>
      <UiButton
        variant="primary"
        :disabled="list.pending.value || !chosen.length"
        @click="start"
      >
        {{ chosen.length === 1 ? 'Baixar 1 capítulo' : `Baixar ${chosen.length} capítulos` }}
      </UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.form {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-4);
}

.check {
  display: flex;
  gap: var(--space-2);
  align-items: center;
  min-height: 2.75rem;
}

.muted {
  margin: 0;
  color: var(--muted);
  font-size: var(--text-sm);
}
</style>
