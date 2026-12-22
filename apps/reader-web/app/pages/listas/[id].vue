<script setup lang="ts">
import { ArrowUpDown, Lock, Pencil, Trash2, X } from 'lucide-vue-next'
import { DELETE_LIST, READING_LIST, REORDER_LIST, SET_WORK_IN_LIST } from '~/graphql/operations'
import type { Connection, ReadingListTexts, WorkCard } from '~/graphql/types'

definePageMeta({ middleware: 'auth' })
const api = useApi()
const route = useRoute()
const toast = useUiToast()
const id = computed(() => String(route.params.id))

type Detail = ReadingListTexts & { works: Connection<WorkCard> }
const works = ref<WorkCard[]>([])
// at most 200 works, 50 at a time (query complexity)
const { data, error, pending, refresh } = useAsync(async () => {
  let list: Detail | null = null
  const all: WorkCard[] = []
  let after: string | null = null
  do {
    const page: Detail | null = (await api.request<{ readingList: Detail | null }>(READING_LIST, { id: id.value, after })).readingList
    if (!page) return null
    list ??= page
    all.push(...page.works.nodes)
    after = page.works.pageInfo.hasNextPage ? page.works.pageInfo.endCursor : null
  } while (after)
  works.value = all
  return list
}, { watch: [id] })
const list = computed(() => data.value ?? null)
useHead({ title: () => `${list.value?.title ?? 'Lista'} — Mangytoons` })

const editing = ref(false)
function saved(l: ReadingListTexts) {
  if (data.value) Object.assign(data.value, { title: l.title, description: l.description })
  toast.push({ title: 'Lista salva', tone: 'ok' })
}

// ----- organizing: every change is saved at once, one request at a time --------------
const organizing = ref(false)
const failed = ref('')
let sending = false
let waiting = false
async function saveOrder(order: WorkCard[]) {
  works.value = order
  waiting = true
  if (sending) return
  sending = true
  failed.value = ''
  try {
    while (waiting) {
      waiting = false
      await api.request(REORDER_LIST, { id: id.value, w: works.value.map(w => w.id) })
    }
  }
  catch (e) {
    waiting = false
    failed.value = `A ordem não foi salva: ${errorMessage(e)}`
    await refresh()
  }
  finally {
    sending = false
  }
}
const removing = ref<string | null>(null)
async function put(work: WorkCard, present: boolean) {
  await api.request(SET_WORK_IN_LIST, { l: id.value, w: work.id, p: present })
}
async function remove(work: WorkCard) {
  if (removing.value) return
  removing.value = work.id
  failed.value = ''
  try {
    await put(work, false)
    works.value = works.value.filter(w => w.id !== work.id)
    if (!works.value.length) organizing.value = false
    toast.push({ title: 'Obra removida da lista', description: work.title, tone: 'ok' })
    // the button that had the focus is gone
    nextTick(() => document.getElementById('organizar')?.focus())
  }
  catch (e) {
    failed.value = errorMessage(e)
  }
  finally {
    removing.value = null
  }
}

const confirmDelete = ref(false)
const deleting = ref(false)
async function destroy() {
  deleting.value = true
  try {
    await api.request(DELETE_LIST, { id: id.value })
    toast.push({ title: 'Lista excluída', tone: 'ok' })
    await navigateTo({ path: '/biblioteca', query: { aba: 'listas' } }, { replace: true })
  }
  catch (e) {
    toast.push({ title: 'Não foi possível excluir a lista', description: errorMessage(e), tone: 'danger' })
  }
  finally {
    deleting.value = false
  }
}
</script>

<template>
  <StateBlock
    :pending="pending && !data"
    :error="error"
    :empty="!pending && !list"
    @retry="refresh"
  >
    <template #empty>
      <h1 class="sr-only">
        Lista não encontrada
      </h1>
      <UiEmptyState
        title="Lista não encontrada"
        description="Ela pode ter sido excluída ou ser de outra pessoa."
      >
        <UiButton :to="{ path: '/biblioteca', query: { aba: 'listas' } }">
          Ver minhas listas
        </UiButton>
      </UiEmptyState>
    </template>
    <div v-if="list">
      <header class="head">
        <p class="eyebrow">
          Lista
        </p>
        <h1>{{ list.title }}</h1>
        <p
          v-if="list.description"
          class="description"
        >
          {{ list.description }}
        </p>
        <p class="hint">
          <Lock
            :size="14"
            aria-hidden="true"
          />
          Só você vê · {{ workCountLabel(works.length) }}
        </p>
        <div class="actions">
          <UiButton
            v-if="works.length"
            id="organizar"
            size="sm"
            :icon="ArrowUpDown"
            :aria-pressed="organizing"
            @click="organizing = !organizing"
          >
            {{ organizing ? 'Concluir' : 'Organizar' }}
          </UiButton>
          <UiButton
            size="sm"
            :icon="Pencil"
            @click="editing = true"
          >
            Editar
          </UiButton>
          <UiButton
            size="sm"
            variant="ghost"
            :icon="Trash2"
            @click="confirmDelete = true"
          >
            Excluir
          </UiButton>
        </div>
        <p
          v-if="failed"
          class="field-error"
          role="alert"
        >
          {{ failed }}
        </p>
      </header>

      <UiEmptyState
        v-if="!works.length"
        title="Esta lista está vazia"
        description="Na página de uma obra, use &quot;Adicionar a uma lista&quot;."
      >
        <UiButton
          to="/catalogo"
          variant="primary"
        >
          Explorar o catálogo
        </UiButton>
      </UiEmptyState>
      <UiOrderedList
        v-else-if="organizing"
        :model-value="works"
        label="Obras da lista"
        @update:model-value="saveOrder"
      >
        <template #default="{ item }">
          <span class="row">
            <WorkCover
              class="thumb"
              :cover="item.cover"
              :title="item.title"
              sizes="2.5rem"
              decorative
            />
            <span class="name">{{ item.title }}</span>
          </span>
        </template>
        <template #actions="{ item }">
          <UiIconButton
            :icon="X"
            :label="`Remover ${item.title}`"
            size="sm"
            :disabled="removing === item.id"
            @click="remove(item)"
          />
        </template>
      </UiOrderedList>
      <WorkGrid
        v-else
        :works="works"
        :eager="6"
      />

      <ListFormDialog
        v-model:open="editing"
        :list="list"
        @saved="saved"
      />
      <UiDialog
        v-model:open="confirmDelete"
        title="Excluir a lista?"
        :description="`&quot;${list.title}&quot; será excluída para sempre. As obras continuam no catálogo e na sua biblioteca.`"
        size="sm"
      >
        <template #footer>
          <UiButton
            variant="ghost"
            @click="confirmDelete = false"
          >
            Cancelar
          </UiButton>
          <UiButton
            variant="danger"
            :loading="deleting"
            @click="destroy"
          >
            Excluir lista
          </UiButton>
        </template>
      </UiDialog>
    </div>
  </StateBlock>
</template>

<style scoped>
.head {
  margin-bottom: var(--space-6);
}

.head h1 {
  margin: var(--space-1) 0 var(--space-2);
  overflow-wrap: anywhere;
}

.description {
  max-width: 42rem;
  margin: 0 0 var(--space-2);
  overflow-wrap: anywhere;
  white-space: pre-line;
}

.head .hint {
  display: flex;
  gap: var(--space-1);
  align-items: center;
  margin: 0;
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  margin-top: var(--space-4);
}

.row {
  display: grid;
  grid-template-columns: 2.5rem minmax(0, 1fr);
  gap: var(--space-3);
  align-items: center;
}

.thumb {
  border-radius: var(--radius-sm);
}

.name {
  overflow-wrap: anywhere;
}
</style>
