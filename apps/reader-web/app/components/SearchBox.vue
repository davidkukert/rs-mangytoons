<script setup lang="ts">
import { ArrowRight, Search } from 'lucide-vue-next'
import { SEARCH_SUGGESTIONS } from '~/graphql/operations'
import type { Image } from '~/graphql/types'

/**
 * Work search with suggestions (ARIA 1.2 combobox with a listbox popup).
 * - typing shows up to 6 matching works plus "see all results";
 * - arrow keys move through the suggestions, Enter opens the highlighted one;
 * - Enter without a highlighted suggestion searches the catalog.
 */
const props = defineProps<{
  id: string
  autofocus?: boolean
  /** suggestions flow below the field instead of floating (inside dialogs) */
  inline?: boolean
}>()
const emit = defineEmits<{ navigate: [] }>()

interface Suggestion { id: string, slug: string, title: string, type: string, cover: Image | null }

const api = useApi()
const route = useRoute()
const router = useRouter()
const query = ref(typeof route.query.q === 'string' ? route.query.q : '')
const results = ref<Suggestion[]>([])
const total = ref(0)
const open = ref(false)
const active = ref(-1)
const loading = ref(false)
const input = ref<HTMLInputElement | null>(null)
const listId = `${props.id}-sugestoes`
let timer: ReturnType<typeof setTimeout> | undefined
let seq = 0

const term = computed(() => query.value.trim())
/** suggestions + the "see all" row */
const optionCount = computed(() => (term.value ? results.value.length + 1 : 0))
const status = computed(() => {
  if (!open.value || !term.value || loading.value) return ''
  return results.value.length ? `${results.value.length} sugestões. Use as setas para escolher.` : 'Nenhuma sugestão.'
})

watch(query, () => {
  clearTimeout(timer)
  active.value = -1
  if (term.value.length < 2) {
    results.value = []
    total.value = 0
    open.value = !!term.value
    return
  }
  timer = setTimeout(fetchSuggestions, 250)
})

watch(() => route.query.q, (q) => {
  if (route.path === '/catalogo') query.value = typeof q === 'string' ? q : ''
})

async function fetchSuggestions() {
  const mine = ++seq
  loading.value = true
  try {
    const d = await api.request<{ works: { totalCount: number, nodes: Suggestion[] } }>(SEARCH_SUGGESTIONS, { q: term.value })
    if (mine !== seq) return
    results.value = d.works.nodes
    total.value = d.works.totalCount
    open.value = document.activeElement === input.value
  }
  catch {
    if (mine === seq) results.value = []
  }
  finally {
    if (mine === seq) loading.value = false
  }
}

function optionId(i: number) {
  return `${props.id}-opcao-${i}`
}

function move(delta: number) {
  if (!optionCount.value) return
  open.value = true
  const next = active.value + delta
  active.value = next < -1 ? optionCount.value - 1 : next >= optionCount.value ? -1 : next
}

function close() {
  open.value = false
  active.value = -1
}

function go(to: string) {
  close()
  emit('navigate')
  router.push(to)
}

function searchAll() {
  go(term.value ? `/catalogo?q=${encodeURIComponent(term.value)}` : '/catalogo')
}

function choose(i: number) {
  const s = results.value[i]
  if (s) go(`/obras/${s.slug}`)
  else searchAll()
}

function onEnter() {
  if (open.value && active.value >= 0) choose(active.value)
  else searchAll()
}

/** Esc closes the suggestions, then clears the text; only then it reaches the dialog around. */
function onEscape(event: KeyboardEvent) {
  if (open.value && optionCount.value) close()
  else if (query.value) query.value = ''
  else return
  event.preventDefault()
}

onMounted(() => {
  if (props.autofocus) input.value?.focus()
})
onBeforeUnmount(() => clearTimeout(timer))
</script>

<template>
  <form
    role="search"
    class="search-box"
    @submit.prevent="onEnter"
  >
    <label
      :for="id"
      class="sr-only"
    >Buscar obras</label>
    <span class="search-field">
      <Search
        class="search-icon"
        :size="18"
        aria-hidden="true"
      />
      <input
        :id="id"
        ref="input"
        v-model="query"
        class="input"
        type="search"
        placeholder="Buscar obras, autores…"
        maxlength="200"
        autocomplete="off"
        role="combobox"
        aria-autocomplete="list"
        :aria-expanded="open && optionCount > 0"
        :aria-controls="listId"
        :aria-activedescendant="open && active >= 0 ? optionId(active) : undefined"
        @keydown.down.prevent="move(1)"
        @keydown.up.prevent="move(-1)"
        @keydown.esc="onEscape"
        @focus="open = term.length > 0"
        @blur="close"
      >
    </span>
    <ul
      v-show="open && optionCount > 0"
      :id="listId"
      role="listbox"
      class="suggestions"
      :class="{ inline }"
      aria-label="Sugestões"
    >
      <li
        v-for="(s, i) in results"
        :id="optionId(i)"
        :key="s.id"
        role="option"
        class="option"
        :aria-selected="active === i"
        @mousedown.prevent
        @click="choose(i)"
        @mousemove="active = i"
      >
        <span class="thumb">
          <img
            v-if="s.cover"
            :src="smallestUrl(s.cover)"
            alt=""
            loading="lazy"
          >
        </span>
        <span class="text">
          <span class="title">{{ s.title }}</span>
          <span class="meta">{{ WORK_TYPE_LABEL[s.type] ?? s.type }}</span>
        </span>
      </li>
      <li
        :id="optionId(results.length)"
        role="option"
        class="option all"
        :aria-selected="active === results.length"
        @mousedown.prevent
        @click="searchAll"
        @mousemove="active = results.length"
      >
        <span class="text">
          {{ total > results.length ? `Ver todos os ${total} resultados` : 'Buscar no catálogo' }}
          para “{{ term }}”
        </span>
        <ArrowRight
          :size="16"
          aria-hidden="true"
        />
      </li>
    </ul>
    <p
      class="sr-only"
      aria-live="polite"
    >
      {{ status }}
    </p>
  </form>
</template>

<style scoped>
.search-box {
  position: relative;
  width: 100%;
}

.search-field {
  position: relative;
  display: block;
}

.search-icon {
  position: absolute;
  left: var(--space-3);
  top: 50%;
  transform: translateY(-50%);
  color: var(--subtle);
  pointer-events: none;
}

.input {
  padding-left: var(--space-10);
  border-radius: var(--radius-full);
  background: var(--surface-2);
  border-color: var(--border);
}

.input:hover:not(:focus) {
  border-color: var(--border-strong);
}

.input::-webkit-search-cancel-button {
  cursor: pointer;
}

.suggestions {
  position: absolute;
  top: calc(100% + var(--space-2));
  left: 0;
  right: 0;
  z-index: var(--z-overlay);
  margin: 0;
  padding: var(--space-1);
  list-style: none;
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface);
  box-shadow: var(--shadow-lg);
  animation: ui-pop-in var(--duration-fast) var(--ease-out);
}

.suggestions.inline {
  position: static;
  margin-top: var(--space-2);
  padding: 0;
  border: 0;
  box-shadow: none;
  animation: none;
}

.option {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-2);
  border-radius: var(--radius-md);
  cursor: pointer;
}

.option[aria-selected='true'] {
  background: var(--surface-2);
}

.thumb {
  flex: none;
  width: 2.25rem;
  aspect-ratio: 2 / 3;
  overflow: hidden;
  border-radius: var(--radius-xs);
  background: var(--surface-3);
}

.thumb img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}

.text {
  display: grid;
  min-width: 0;
}

.title {
  overflow: hidden;
  font-weight: var(--weight-semibold);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.meta {
  color: var(--muted);
  font-size: var(--text-sm);
}

.all {
  justify-content: space-between;
  min-height: var(--control-h);
  color: var(--accent-text);
  font-weight: var(--weight-semibold);
}

.all .text {
  display: block;
  padding-inline: var(--space-1);
}
</style>
