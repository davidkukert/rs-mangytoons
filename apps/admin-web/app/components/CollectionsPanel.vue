<script setup lang="ts">
import { Copy, LibraryBig, Plus } from 'lucide-vue-next'
import { COLLECTION, COLLECTIONS, DELETE_COLLECTION, REORDER_COLLECTIONS, SAVE_COLLECTION } from '~/graphql/operations'
import { collectionNote, MAX_COLLECTION_WORKS, type CollectionFull, type CollectionRow, type ShowcaseWork } from '~/utils/showcase'

/** Lists of works with their own page, shown on the home page in this order. */
const api = useApi()
const toast = useToast()
const { confirm } = useConfirm()

const rows = ref<CollectionRow[]>([])
const { pending, error, refresh } = useAsync(async () => {
  rows.value = (await api.request<{ collections: CollectionRow[] }>(COLLECTIONS)).collections
  return true
})

const ordering = ref(false)
async function reorder(list: CollectionRow[]) {
  const before = rows.value
  rows.value = list
  ordering.value = true
  if (!await withFeedback(() => api.request(REORDER_COLLECTIONS, { ids: list.map(c => c.id) }), 'Ordem salva.')) rows.value = before
  ordering.value = false
}

const open = ref(false)
const form = reactive({ id: null as string | null, title: '', slug: '', description: '', isPublished: false })
const works = ref<ShowcaseWork[]>([])
const saving = ref(false)
const formError = ref<string | null>(null)
const tried = ref(false)
const titleError = computed(() => (tried.value && !form.title.trim() ? 'Dê um título à coleção.' : null))
const loadingId = ref<string | null>(null)
const credit = ref<string | null>(null)

async function edit(c: { id: string } | null) {
  let full: CollectionFull | null = null
  if (c) {
    loadingId.value = c.id
    try {
      full = (await api.request<{ collection: CollectionFull | null }>(COLLECTION, { id: c.id })).collection
      if (!full) return await refresh()
    }
    catch (e) {
      return toast.error(e)
    }
    finally {
      loadingId.value = null
    }
  }
  Object.assign(form, { id: full?.id ?? null, title: full?.title ?? '', slug: full?.slug ?? '', description: full?.description ?? '', isPublished: full?.isPublished ?? false })
  credit.value = full?.credit ?? null
  works.value = full?.works ?? []
  formError.value = null
  tried.value = false
  open.value = true
}

const copying = ref(false)
async function copied(id: string) {
  await refresh()
  await edit({ id })
}

async function save() {
  tried.value = true
  if (titleError.value) return
  saving.value = true
  formError.value = null
  try {
    await api.request(SAVE_COLLECTION, {
      id: form.id,
      i: { title: form.title.trim(), slug: form.slug.trim() || undefined, description: form.description.trim(), isPublished: form.isPublished, workIds: works.value.map(w => w.id) },
    })
    toast.ok('Coleção salva.')
    open.value = false
    await refresh()
  }
  catch (e) {
    formError.value = errorMessage(e)
  }
  finally {
    saving.value = false
  }
}

async function remove(c: CollectionRow) {
  if (!await confirm({ title: `Excluir “${c.title}”?`, message: 'A lista é apagada de vez; as obras continuam no catálogo. Para só tirar do site, edite e desmarque “Publicada”.', confirmLabel: 'Excluir', danger: true })) return
  if (await withFeedback(() => api.request(DELETE_COLLECTION, { id: c.id }), 'Coleção excluída.')) await refresh()
}
</script>

<template>
  <StateBlock
    :pending="pending && !rows.length"
    :error="error"
    @retry="refresh"
  >
    <div class="panel">
      <div class="top">
        <p class="muted lead">
          As publicadas aparecem no início, nesta ordem (até 6), e têm uma página própria.
        </p>
        <UiButton
          :icon="Copy"
          @click="copying = true"
        >
          Copiar de uma lista
        </UiButton>
        <UiButton
          variant="primary"
          :icon="Plus"
          @click="edit(null)"
        >
          Nova coleção
        </UiButton>
      </div>
      <UiOrderedList
        v-if="rows.length"
        :model-value="rows"
        :disabled="ordering"
        stack-actions
        label="Coleções"
        @update:model-value="reorder"
      >
        <template #default="{ item }">
          <strong>{{ item.title }}</strong>
          <span
            class="badge"
            :class="item.isPublished ? 'ok' : 'warn'"
          >{{ item.isPublished ? 'Publicada' : 'Rascunho' }}</span>
          <span class="muted note">{{ collectionNote(item) }}</span>
        </template>
        <template #actions="{ item }">
          <UiButton
            size="sm"
            :loading="loadingId === item.id"
            @click="edit(item)"
          >
            Editar<span class="sr-only"> {{ item.title }}</span>
          </UiButton>
          <UiButton
            size="sm"
            variant="danger"
            @click="remove(item)"
          >
            Excluir<span class="sr-only"> {{ item.title }}</span>
          </UiButton>
        </template>
      </UiOrderedList>
      <UiEmptyState
        v-else
        :icon="LibraryBig"
        title="Nenhuma coleção ainda"
        description="Reúna obras em listas como “Para começar” ou “Terror curto”."
      />
    </div>

    <CopyListDialog
      v-model:open="copying"
      @copied="copied"
    />
    <UiDialog
      v-model:open="open"
      :title="form.id ? 'Editar coleção' : 'Nova coleção'"
      size="lg"
      persistent
    >
      <form
        id="collection-form"
        novalidate
        @submit.prevent="save"
      >
        <p
          v-if="formError"
          class="alert alert-error"
          role="alert"
        >
          {{ formError }}
        </p>
        <p v-if="credit">
          A página credita a lista de <strong>{{ credit }}</strong>.
        </p>
        <UiField
          label="Título"
          :error="titleError"
          required
        >
          <UiInput
            v-model="form.title"
            maxlength="80"
          />
        </UiField>
        <UiField
          label="Endereço da página"
          :hint="`/colecoes/${form.slug.trim() || '…'} (vazio: criado a partir do título)`"
        >
          <UiInput
            v-model="form.slug"
            maxlength="120"
          />
        </UiField>
        <UiField label="Descrição">
          <UiTextarea
            v-model="form.description"
            rows="2"
            maxlength="500"
          />
        </UiField>
        <WorkPicker
          v-model="works"
          label="Obras da coleção"
          :max="MAX_COLLECTION_WORKS"
        />
        <label class="row publish"><input
          v-model="form.isPublished"
          type="checkbox"
        > Publicada (aparece aos leitores)</label>
      </form>
      <template #footer>
        <UiButton @click="open = false">
          Cancelar
        </UiButton>
        <UiButton
          variant="primary"
          type="submit"
          form="collection-form"
          :loading="saving"
        >
          Salvar
        </UiButton>
      </template>
    </UiDialog>
  </StateBlock>
</template>

<style scoped>
.panel {
  display: grid;
  gap: var(--space-4);
  max-width: 56rem;
}

.top {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
}

.lead {
  flex: 1 1 16rem;
  margin: 0;
}

.panel .badge {
  margin-inline: var(--space-2);
}

.note {
  font-size: var(--text-sm);
}

.publish {
  flex-wrap: nowrap;
  margin-top: var(--space-4);
}
</style>
