<script setup lang="ts">
import type { Component } from 'vue'
import { BookOpen, CornerDownLeft, Plus, Search, User } from 'lucide-vue-next'
import { QUICK_USERS, QUICK_WORKS } from '~/graphql/operations'

/**
 * Quick search (Ctrl+K / ⌘K): panel pages, works and accounts, by keyboard.
 * A combobox with a listbox (APG pattern): arrows move, Enter opens.
 */
const open = defineModel<boolean>('open', { default: false })
const api = useApi()
const { permissions, can } = useSession()
const router = useRouter()

interface Result { id: string, group: 'Páginas' | 'Obras' | 'Usuários', label: string, hint?: string, icon: Component, to: string }

// focus the field as it appears (the dialog keeps focus that is already inside it)
const vAutofocus = { mounted: (el: HTMLElement) => el.focus() }

const query = ref('')
const debounced = useDebounced(query, 200)
const works = ref<Result[]>([])
const users = ref<Result[]>([])
const searching = ref(false)
const active = ref(0)

function normalize(s: string) {
  return s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()
}

const pages = computed<Result[]>(() => {
  const q = normalize(query.value.trim())
  const items: Result[] = allowedNav(permissions.value).map(i => ({ id: `p${i.to}`, group: 'Páginas', label: i.label, icon: i.icon, to: i.to }))
  if (can('works.manage')) items.push({ id: 'p-nova', group: 'Páginas', label: 'Nova obra', hint: 'Criar', icon: Plus, to: '/obras/nova' })
  return q ? items.filter(i => normalize(i.label).includes(q)) : items
})

/** the works or the people couldn't be searched */
const failure = ref('')
watch(debounced, async (q) => {
  const term = q.trim()
  failure.value = ''
  if (term.length < 2) {
    works.value = []
    users.value = []
    return
  }
  searching.value = true
  const jobs: Promise<void>[] = []
  if (can('works.manage') || can('chapters.manage')) {
    jobs.push(api.request<{ works: { nodes: { id: string, title: string, type: string, publicationStatus: string }[] } }>(QUICK_WORKS, { q: term })
      .then((d) => {
        works.value = d.works.nodes.map(w => ({
          id: `w${w.id}`, group: 'Obras', label: w.title, hint: `${WORK_TYPE_LABEL[w.type] ?? w.type} · ${PUBLICATION_LABEL[w.publicationStatus] ?? ''}`, icon: BookOpen, to: `/obras/${w.id}`,
        }))
      }))
  }
  if (can('users.read')) {
    jobs.push(api.request<{ users: { nodes: { id: string, username: string, displayName: string, email: string }[] } }>(QUICK_USERS, { q: term })
      .then((d) => {
        users.value = d.users.nodes.map(u => ({ id: `u${u.id}`, group: 'Usuários', label: u.displayName, hint: `@${u.username}`, icon: User, to: `/usuarios/${u.id}` }))
      }))
  }
  const failed = (await Promise.allSettled(jobs)).find(r => r.status === 'rejected')
  failure.value = failed ? errorMessage(failed.reason) : ''
  searching.value = false
})

const results = computed(() => [...pages.value, ...works.value, ...users.value])
const groups = computed(() => (['Páginas', 'Obras', 'Usuários'] as const)
  .map(g => ({ group: g, items: results.value.filter(r => r.group === g) }))
  .filter(g => g.items.length))
watch(results, () => {
  active.value = 0
})

watch(open, (o) => {
  if (o) return
  query.value = ''
  works.value = []
  users.value = []
})

function go(r: Result | undefined) {
  if (!r) return
  open.value = false
  router.push(r.to)
}

function onKey(e: KeyboardEvent) {
  const n = results.value.length
  if (!n) return
  if (e.key === 'ArrowDown') active.value = (active.value + 1) % n
  else if (e.key === 'ArrowUp') active.value = (active.value - 1 + n) % n
  else if (e.key === 'Home') active.value = 0
  else if (e.key === 'End') active.value = n - 1
  else if (e.key === 'Enter') go(results.value[active.value])
  else return
  e.preventDefault()
  nextTick(() => document.getElementById(`cmd-${results.value[active.value]?.id}`)?.scrollIntoView({ block: 'nearest' }))
}
</script>

<template>
  <UiDialog
    v-model:open="open"
    title="Pesquisa rápida"
    placement="top"
    size="md"
  >
    <div class="palette">
      <div class="field-row">
        <Search
          :size="18"
          aria-hidden="true"
        />
        <input
          v-model="query"
          v-autofocus
          class="query"
          type="text"
          role="combobox"
          aria-label="Pesquisar páginas, obras e usuários"
          aria-autocomplete="list"
          aria-expanded="true"
          aria-controls="cmd-list"
          :aria-activedescendant="results[active] ? `cmd-${results[active]!.id}` : undefined"
          placeholder="Páginas, obras, usuários…"
          autocomplete="off"
          spellcheck="false"
          @keydown="onKey"
        >
      </div>
      <div
        id="cmd-list"
        role="listbox"
        aria-label="Resultados"
        class="list"
      >
        <div
          v-for="g in groups"
          :key="g.group"
          role="group"
          :aria-labelledby="`cmd-g-${g.group}`"
        >
          <p
            :id="`cmd-g-${g.group}`"
            class="group"
            role="presentation"
          >
            {{ g.group }}
          </p>
          <div
            v-for="r in g.items"
            :id="`cmd-${r.id}`"
            :key="r.id"
            role="option"
            class="option"
            :aria-selected="results[active]?.id === r.id"
            @click="go(r)"
            @pointermove="active = results.indexOf(r)"
          >
            <component
              :is="r.icon"
              :size="16"
              aria-hidden="true"
            />
            <span class="label">{{ r.label }}</span>
            <span
              v-if="r.hint"
              class="hint"
            >{{ r.hint }}</span>
            <CornerDownLeft
              v-if="results[active]?.id === r.id"
              class="enter"
              :size="14"
              aria-hidden="true"
            />
          </div>
        </div>
      </div>
      <p
        class="status"
        role="status"
      >
        <template v-if="searching">
          Buscando…
        </template>
        <template v-else-if="failure">
          A busca falhou. {{ failure }}
        </template>
        <template v-else-if="!results.length">
          Nada encontrado para "{{ query }}".
        </template>
        <template v-else-if="query.trim().length === 1">
          Digite ao menos 2 letras para buscar obras e usuários.
        </template>
      </p>
    </div>
  </UiDialog>
</template>

<style scoped>
.palette {
  display: grid;
  gap: var(--space-2);
}

.field-row {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: 0 var(--space-3);
  border: var(--border-width) solid var(--border-strong);
  border-radius: var(--radius-md);
  color: var(--muted);
}

.field-row:focus-within {
  border-color: var(--accent);
  box-shadow: var(--shadow-sm);
}

.query {
  flex: 1;
  min-width: 0;
  height: var(--control-h-lg);
  border: 0;
  background: none;
  color: var(--fg);
  font: inherit;
  font-size: var(--text-base);
  outline: none;
}

.list {
  max-height: min(60vh, 26rem);
  overflow-y: auto;
}

.group {
  margin: var(--space-3) 0 var(--space-1);
  padding: 0 var(--space-2);
  color: var(--muted);
  font-size: var(--text-xs);
  font-weight: var(--weight-semibold);
  letter-spacing: var(--tracking-wide);
  text-transform: uppercase;
}

.option {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-2);
  border-radius: var(--radius-sm);
  cursor: pointer;
}

.option[aria-selected='true'] {
  background: var(--accent-soft);
  color: var(--accent-soft-fg);
}

.label {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.hint {
  flex: none;
  color: var(--muted);
  font-size: var(--text-sm);
}

.enter {
  margin-left: auto;
  flex: none;
}

.status {
  min-height: 1lh;
  margin: 0;
  color: var(--muted);
  font-size: var(--text-sm);
}
</style>
