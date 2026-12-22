<script setup lang="ts">
import { Check, Plus } from 'lucide-vue-next'

/**
 * Multiple choice with search (APG combobox + listbox, `aria-multiselectable`).
 * Chosen items show as removable chips above the field; the list opens on
 * focus or typing, arrows move, Enter toggles, Backspace in an empty field
 * removes the last chip and Esc closes. With `creatable`, an option
 * "Criar “texto”" emits `create` (the parent creates it and adds the id).
 */
const props = withDefaults(defineProps<{
  id: string
  label: string
  options: { id: string, name: string }[]
  hint?: string
  placeholder?: string
  /** offer to create what was typed when nothing matches exactly */
  creatable?: boolean
  /** a create request is running */
  creating?: boolean
  /** item name, singular (used in the create option and messages) */
  noun?: string
}>(), { hint: undefined, placeholder: 'Buscar…', creatable: false, creating: false, noun: 'item' })

const model = defineModel<string[]>({ required: true })
const emit = defineEmits<{ create: [name: string] }>()

const query = ref('')
const open = ref(false)
const active = ref(0)
const input = ref<HTMLInputElement | null>(null)
const announcement = ref('')

function normalize(s: string) {
  return s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().trim()
}

const byId = computed(() => new Map(props.options.map(o => [o.id, o])))
const chosen = computed(() => model.value.map(id => byId.value.get(id)).filter((o): o is { id: string, name: string } => !!o))
const filtered = computed(() => {
  const q = normalize(query.value)
  return q ? props.options.filter(o => normalize(o.name).includes(q)) : props.options
})
const canCreate = computed(() => {
  const q = query.value.trim()
  return props.creatable && !!q && !props.options.some(o => normalize(o.name) === normalize(q))
})
/** rows of the list: options, then the create row */
const rows = computed(() => [
  ...filtered.value.map(o => ({ key: o.id, option: o as { id: string, name: string } | null })),
  ...(canCreate.value ? [{ key: '__create', option: null }] : []),
])
watch(rows, () => {
  active.value = Math.min(active.value, Math.max(0, rows.value.length - 1))
})

const listId = computed(() => `${props.id}-lista`)
const optionId = (key: string) => `${props.id}-op-${key}`

function toggle(o: { id: string, name: string }) {
  const on = !model.value.includes(o.id)
  model.value = on ? [...model.value, o.id] : model.value.filter(v => v !== o.id)
  announcement.value = `${o.name} ${on ? 'adicionado' : 'removido'}.`
}
function remove(o: { id: string, name: string }) {
  model.value = model.value.filter(v => v !== o.id)
  announcement.value = `${o.name} removido.`
  input.value?.focus()
}
function choose(index: number) {
  const row = rows.value[index]
  if (!row) return
  if (row.option) toggle(row.option)
  else {
    emit('create', query.value.trim())
    query.value = ''
  }
}

function onKey(e: KeyboardEvent) {
  const n = rows.value.length
  switch (e.key) {
    case 'ArrowDown':
      if (!open.value) open.value = true
      else if (n) active.value = (active.value + 1) % n
      break
    case 'ArrowUp':
      if (n) active.value = (active.value - 1 + n) % n
      break
    case 'Home':
      if (!open.value) return
      active.value = 0
      break
    case 'End':
      if (!open.value) return
      active.value = Math.max(0, n - 1)
      break
    case 'Enter':
      if (!open.value || !n) return
      choose(active.value)
      break
    case 'Escape':
      if (!open.value) return
      open.value = false
      break
    case 'Backspace':
      if (query.value || !chosen.value.length) return
      remove(chosen.value.at(-1)!)
      break
    default:
      return
  }
  e.preventDefault()
  nextTick(() => {
    const row = rows.value[active.value]
    if (row) document.getElementById(optionId(row.key))?.scrollIntoView({ block: 'nearest' })
  })
}

function onBlur(e: FocusEvent) {
  const next = e.relatedTarget as Node | null
  if (next && (e.currentTarget as HTMLElement).closest('.ui-multi')?.contains(next)) return
  open.value = false
}
watch(query, () => {
  open.value = true
  active.value = 0
})
</script>

<template>
  <div
    class="ui-multi field"
    @focusout="onBlur"
  >
    <label
      :for="id"
      class="label"
    >{{ label }}</label>
    <ul
      v-if="chosen.length"
      class="ui-multi-chosen"
      :aria-label="`${label} selecionados`"
    >
      <li
        v-for="o in chosen"
        :key="o.id"
      >
        <UiChip
          removable
          :remove-label="`Remover ${o.name}`"
          @remove="remove(o)"
        >
          {{ o.name }}
        </UiChip>
      </li>
    </ul>
    <input
      :id="id"
      ref="input"
      v-model="query"
      class="input"
      type="text"
      role="combobox"
      autocomplete="off"
      aria-autocomplete="list"
      :aria-expanded="open"
      :aria-controls="listId"
      :aria-activedescendant="open && rows[active] ? optionId(rows[active]!.key) : undefined"
      :aria-describedby="hint ? `${id}-ajuda` : undefined"
      :placeholder="placeholder"
      @focus="open = true"
      @click="open = true"
      @keydown="onKey"
    >
    <p
      v-if="hint"
      :id="`${id}-ajuda`"
      class="hint"
    >
      {{ hint }}
    </p>
    <div
      v-show="open"
      :id="listId"
      class="ui-multi-list"
      role="listbox"
      aria-multiselectable="true"
      :aria-label="label"
      tabindex="-1"
    >
      <div
        v-for="(row, i) in rows"
        :id="optionId(row.key)"
        :key="row.key"
        role="option"
        class="ui-multi-option"
        :class="{ active: i === active, create: !row.option }"
        :aria-selected="row.option ? model.includes(row.option.id) : false"
        @pointerdown.prevent
        @click="choose(i)"
        @pointermove="active = i"
      >
        <template v-if="row.option">
          <span class="ui-multi-check">
            <Check
              v-if="model.includes(row.option.id)"
              :size="14"
              aria-hidden="true"
            />
          </span>
          {{ row.option.name }}
        </template>
        <template v-else>
          <Plus
            :size="14"
            aria-hidden="true"
          />
          {{ creating ? 'Criando…' : `Criar ${noun} “${query.trim()}”` }}
        </template>
      </div>
      <p
        v-if="!rows.length"
        class="ui-multi-empty"
      >
        Nada encontrado.
      </p>
    </div>
    <p
      class="sr-only"
      aria-live="polite"
    >
      {{ announcement }}
    </p>
  </div>
</template>

<style scoped>
.ui-multi {
  position: relative;
}

.ui-multi-chosen {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1-5);
  margin: 0 0 var(--space-1-5);
  padding: 0;
  list-style: none;
}

.ui-multi-list {
  position: absolute;
  top: 100%;
  right: 0;
  left: 0;
  z-index: var(--z-raised);
  max-height: 15rem;
  margin-top: var(--space-1);
  padding: var(--space-1);
  overflow-y: auto;
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-md);
  background: var(--surface);
  box-shadow: var(--shadow-lg);
}

.ui-multi-option {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-1-5) var(--space-2);
  border-radius: var(--radius-sm);
  font-size: var(--text-sm);
  cursor: pointer;
}

.ui-multi-check {
  display: inline-grid;
  place-items: center;
  flex: none;
  width: 1rem;
  height: 1rem;
  border: var(--border-width) solid var(--border-strong);
  border-radius: var(--radius-xs);
  color: var(--accent-fg);
}

.ui-multi-option[aria-selected='true'] .ui-multi-check {
  border-color: var(--accent);
  background: var(--accent);
}

.ui-multi-option.create {
  color: var(--accent-text);
  font-weight: var(--weight-semibold);
}

.ui-multi-option.active {
  background: var(--accent-soft);
  color: var(--accent-soft-fg);
}

.ui-multi-empty {
  margin: 0;
  padding: var(--space-2);
  color: var(--muted);
  font-size: var(--text-sm);
}
</style>
