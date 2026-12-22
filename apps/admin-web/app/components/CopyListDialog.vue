<script setup lang="ts">
import { COPY_LIST, PUBLIC_LISTS } from '~/graphql/operations'

/** Finds a public list of a reader and copies it to a new draft collection. */
const open = defineModel<boolean>('open', { default: false })
const emit = defineEmits<{ copied: [collectionId: string] }>()

interface PublicList { id: string, title: string, owner: string | null, workCount: number, likeCount: number }
const api = useApi()
const search = ref('')
const lists = ref<PublicList[]>([])
const { pending, error, refresh } = useAsync(async () => {
  lists.value = (await api.request<{ publicLists: { nodes: PublicList[] } }>(PUBLIC_LISTS, { q: search.value.trim() || null })).publicLists.nodes
  return true
}, { immediate: false })
let debounce: ReturnType<typeof setTimeout> | undefined
watch(search, () => {
  clearTimeout(debounce)
  debounce = setTimeout(refresh, 300)
})
watch(open, (v) => {
  if (!v) return
  search.value = ''
  void refresh()
})
onBeforeUnmount(() => clearTimeout(debounce))

const copying = ref<string | null>(null)
async function copy(l: PublicList) {
  copying.value = l.id
  const ok = await withFeedback(async () => {
    const d = await api.request<{ copyListToCollection: { id: string } }>(COPY_LIST, { l: l.id })
    open.value = false
    emit('copied', d.copyListToCollection.id)
  }, 'Coleção criada como rascunho.')
  copying.value = null
  if (!ok) await refresh()
}
</script>

<template>
  <UiDialog
    v-model:open="open"
    title="Copiar uma lista de leitor"
    description="As obras viram uma coleção nova, em rascunho, com crédito a quem criou a lista. Depois você revisa e publica."
  >
    <UiField label="Buscar pelo nome">
      <UiInput
        v-model="search"
        type="search"
        maxlength="80"
        autocomplete="off"
      />
    </UiField>
    <StateBlock
      :pending="pending && !lists.length"
      :error="error"
      @retry="refresh"
    >
      <ul
        v-if="lists.length"
        aria-label="Listas públicas"
      >
        <li
          v-for="l in lists"
          :key="l.id"
        >
          <div>
            <strong>{{ l.title }}</strong>
            <p class="muted">
              De {{ l.owner }} · {{ l.workCount === 1 ? '1 obra' : `${l.workCount} obras` }} · {{ l.likeCount === 1 ? '1 curtida' : `${l.likeCount} curtidas` }}
            </p>
          </div>
          <UiButton
            size="sm"
            :loading="copying === l.id"
            :disabled="!!copying"
            @click="copy(l)"
          >
            Copiar<span class="sr-only"> {{ l.title }}</span>
          </UiButton>
        </li>
      </ul>
      <p
        v-else
        class="muted"
      >
        Nenhuma lista pública encontrada.
      </p>
    </StateBlock>
  </UiDialog>
</template>

<style scoped>
ul {
  max-height: 22rem;
  margin: 0;
  padding: 0;
  overflow-y: auto;
  list-style: none;
}

li {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: var(--space-3);
  align-items: center;
  padding: var(--space-2) 0;
}

li + li {
  border-top: var(--border-width) solid var(--border);
}

li > div {
  overflow-wrap: anywhere;
}

li p {
  margin: 0;
  font-size: var(--text-sm);
}
</style>
