<script setup lang="ts">
import { Plus, X } from 'lucide-vue-next'
import { SHOWCASE_SEARCH } from '~/graphql/operations'
import type { ShowcaseWork } from '~/utils/showcase'

/** Chooses works by searching for them, and their order. */
const props = defineProps<{ label: string, max: number }>()
const works = defineModel<ShowcaseWork[]>({ required: true })

const api = useApi()
const uid = useId()
const query = ref('')
const debounced = useDebounced(query, 250)
const search = useAsync(async () => {
  const q = debounced.value.trim()
  if (q.length < 2) return null
  return (await api.request<{ works: { nodes: ShowcaseWork[] } }>(SHOWCASE_SEARCH, { q })).works.nodes
}, { watch: [debounced] })
const found = computed(() => search.data.value?.filter(w => !works.value.some(x => x.id === w.id)) ?? null)
const full = computed(() => works.value.length >= props.max)
const announcement = ref('')

function add(w: ShowcaseWork) {
  if (full.value) return
  if (found.value?.length === 1) query.value = ''
  works.value = [...works.value, w]
  announcement.value = `${w.title} adicionada, posição ${works.value.length}.`
  document.getElementById(`${uid}-busca`)?.focus()
}
function remove(w: ShowcaseWork) {
  works.value = works.value.filter(x => x.id !== w.id)
  announcement.value = `${w.title} removida.`
  document.getElementById(`${uid}-busca`)?.focus()
}
</script>

<template>
  <div class="picker">
    <div class="field">
      <label :for="`${uid}-busca`">Adicionar obra</label>
      <input
        :id="`${uid}-busca`"
        v-model="query"
        class="input"
        type="search"
        placeholder="Busque pelo título"
        autocomplete="off"
        :aria-describedby="`${uid}-dica`"
        @keydown.enter.prevent
      >
      <p
        :id="`${uid}-dica`"
        class="hint"
      >
        {{ works.length }} de {{ max }} obras{{ full ? ': remova uma para adicionar outra' : '' }}
      </p>
    </div>
    <p
      v-if="search.error.value"
      class="field-error"
      role="alert"
    >
      {{ errorMessage(search.error.value) }}
    </p>
    <ul
      v-else-if="found?.length"
      class="found"
      aria-label="Obras encontradas"
    >
      <li
        v-for="w in found"
        :key="w.id"
      >
        <span class="name">{{ w.title }} <PubBadge
          v-if="w.publicationStatus !== 'PUBLISHED'"
          :status="w.publicationStatus"
        /></span>
        <button
          class="btn btn-sm"
          type="button"
          :disabled="full"
          @click="add(w)"
        >
          <Plus
            :size="16"
            aria-hidden="true"
          />
          Adicionar<span class="sr-only"> {{ w.title }}</span>
        </button>
      </li>
    </ul>
    <p
      v-else-if="found && query.trim().length > 1"
      class="hint"
    >
      Nenhuma outra obra encontrada.
    </p>
    <p
      class="sr-only"
      role="status"
    >
      {{ announcement }}
    </p>

    <UiOrderedList
      v-if="works.length"
      v-model="works"
      :label="label"
    >
      <template #default="{ item }">
        <span class="work">
          <img
            v-if="item.cover"
            class="thumb"
            :src="smallestUrl(item.cover)"
            alt=""
            loading="lazy"
          >
          <span class="name">{{ item.title }} <PubBadge
            v-if="item.publicationStatus !== 'PUBLISHED'"
            :status="item.publicationStatus"
          /></span>
        </span>
      </template>
      <template #actions="{ item }">
        <button
          class="btn btn-ghost btn-icon btn-sm"
          type="button"
          :aria-label="`Remover ${item.title}`"
          @click="remove(item)"
        >
          <X
            :size="16"
            aria-hidden="true"
          />
        </button>
      </template>
    </UiOrderedList>
  </div>
</template>

<style scoped>
.picker {
  display: grid;
  gap: var(--space-3);
}

.picker .field,
.picker > .hint {
  margin: 0;
}

.found {
  display: grid;
  gap: var(--space-1);
  margin: 0;
  padding: var(--space-2);
  border-radius: var(--radius-md);
  background: var(--surface-2);
  list-style: none;
}

.found li {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
}

.work {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}

.name {
  min-width: 0;
  overflow-wrap: anywhere;
}
</style>
