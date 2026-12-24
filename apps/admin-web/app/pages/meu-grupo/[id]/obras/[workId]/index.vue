<script setup lang="ts">
import { FileArchive } from 'lucide-vue-next'
import { CREATE_CHAPTER, WORK_CONTENT } from '~/graphql/operations'
import type { ChapterRow, Connection } from '~/graphql/types'

/** What a group does in a work: its chapters, and the ones already out for reference. */
const group = useMyGroup()
const workId = String(useRoute().params.workId)
const base = `/meu-grupo/${group.id}/obras/${workId}`
const api = useApi()

interface Content { work: { title: string, chapters: Connection<ChapterRow> } | null }
const title = ref('')
const content = useAsync(async () => {
  const all: ChapterRow[] = []
  let after: string | null = null
  do {
    const d: Content = await api.request<Content>(WORK_CONTENT, { id: workId, after })
    if (!d.work) return null
    title.value = d.work.title
    all.push(...d.work.chapters.nodes)
    after = d.work.chapters.pageInfo.hasNextPage ? d.work.chapters.pageInfo.endCursor : null
  } while (after)
  return all
})
useHead(() => ({ title: `${title.value || 'Obra'} — Mangytoons Admin` }))
useTrail(() => [{ label: group.name, to: `/meu-grupo/${group.id}` }, { label: title.value }])

const isMine = (c: ChapterRow) => !!c.groups?.some(g => g.id === group.id)
const view = ref<'mine' | 'all'>('mine')
const rows = computed(() => (content.data.value ?? []).filter(c => view.value === 'all' || isMine(c)).reverse())
const COLUMNS: UiColumn[] = [
  { key: 'label', label: 'Capítulo' },
  { key: 'pageCount', label: 'Páginas', align: 'end' },
  { key: 'publicationStatus', label: 'Situação' },
  { key: 'updatedAt', label: 'Atualizado' },
]

const form = reactive({ number: '', title: '', language: 'pt-BR' })
const busy = ref(false)
const error = ref<unknown>(null)
async function create() {
  busy.value = true
  error.value = null
  try {
    const d = await api.request<{ createChapter: ChapterRow }>(CREATE_CHAPTER, {
      w: workId, g: group.id, i: { number: Number(form.number.replace(',', '.')), title: form.title.trim(), language: form.language.trim() },
    })
    await navigateTo(`${base}/capitulos/${d.createChapter.id}`)
  }
  catch (e) {
    error.value = e
  }
  busy.value = false
}
</script>

<template>
  <StateBlock
    :pending="content.pending.value && !content.data.value"
    :error="content.error.value"
    :empty="!content.pending.value && !content.data.value"
    empty-text="Obra não encontrada, ou o grupo não trabalha mais nela."
    @retry="content.refresh"
  >
    <div
      v-if="content.data.value"
      class="work"
    >
      <div class="page-head">
        <h1>{{ title }}</h1>
        <UiButton
          :icon="FileArchive"
          :to="`${base}/importar`"
        >
          Importar ZIP ou CBZ
        </UiButton>
      </div>
      <section
        class="card"
        aria-labelledby="h-novo"
      >
        <h2 id="h-novo">
          Novo capítulo
        </h2>
        <form
          class="toolbar"
          @submit.prevent="create"
        >
          <div class="field">
            <label for="ch-num">Número</label>
            <input
              id="ch-num"
              v-model="form.number"
              class="input small"
              inputmode="decimal"
              required
            >
          </div>
          <div class="field grow">
            <label for="ch-title">Título (opcional)</label>
            <input
              id="ch-title"
              v-model="form.title"
              class="input"
              maxlength="300"
            >
          </div>
          <div class="field">
            <label for="ch-lang">Idioma</label>
            <input
              id="ch-lang"
              v-model="form.language"
              class="input small"
              maxlength="16"
            >
          </div>
          <UiButton
            type="submit"
            variant="primary"
            :loading="busy"
            :disabled="!form.number.trim()"
          >
            Criar
          </UiButton>
        </form>
        <p
          v-if="error"
          class="field-error"
          role="alert"
        >
          {{ errorMessage(error) }}
        </p>
      </section>
      <UiDataTable
        :columns="COLUMNS"
        :rows="rows"
        :row-key="c => c.id"
        :density-toggle="false"
        label="Capítulos"
        empty-title="Nenhum capítulo do grupo ainda."
        empty-description="Crie o primeiro acima ou importe um arquivo."
      >
        <template #toolbar>
          <label
            class="sr-only"
            for="ver"
          >Mostrar</label>
          <select
            id="ver"
            v-model="view"
            class="input"
          >
            <option value="mine">
              Do grupo
            </option>
            <option value="all">
              Todos da obra
            </option>
          </select>
        </template>
        <template #cell-label="{ row }">
          <NuxtLink
            v-if="isMine(row)"
            :to="`${base}/capitulos/${row.id}`"
          >
            {{ chapterLabel(row) }}
          </NuxtLink>
          <template v-else>
            {{ chapterLabel(row) }}
          </template>
        </template>
        <template #cell-publicationStatus="{ row }">
          <PubBadge
            :status="row.publicationStatus"
            :deleted="!!row.deletedAt"
            :scheduled-at="row.scheduledAt"
            chapter
          />
        </template>
        <template #cell-updatedAt="{ row }">
          {{ relativeTime(row.updatedAt) }}
        </template>
      </UiDataTable>
    </div>
  </StateBlock>
</template>

<style scoped>
.work {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-4);
}

.work > .page-head,
h2,
.toolbar {
  margin: 0;
}

.card {
  display: grid;
  gap: var(--space-3);
}

.grow {
  flex: 1 1 14rem;
}

.small {
  width: 7rem;
}
</style>
