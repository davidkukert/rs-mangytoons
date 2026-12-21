<script setup lang="ts">
import { ArrowLeft, ArrowRight, GripVertical, Replace, Trash2 } from 'lucide-vue-next'
import type { PageRow } from '~/graphql/types'
import { moveItem, reorderKey } from '~/utils/reorder'
import { ACCEPT_ATTR } from '~/utils/upload'

/**
 * Pages of a chapter as a grid of thumbnails. Reorder by dragging, with the
 * arrow buttons, or by keyboard: focus a page, Space picks it up, arrows move
 * it, Space drops it, Esc puts it back. Every move is announced. Each page can
 * also be selected, replaced or removed. The order is saved by the parent.
 */
const props = defineProps<{
  /** replacing and removing are blocked (e.g. the new order is not saved yet) */
  locked?: boolean
  readonly?: boolean
}>()
const pages = defineModel<PageRow[]>('pages', { required: true })
const selected = defineModel<string[]>('selected', { default: () => [] })
const emit = defineEmits<{ replace: [page: PageRow, file: File], remove: [page: PageRow] }>()

const held = ref<string | null>(null)
const heldFrom = ref<PageRow[] | null>(null)
const announcement = ref('')
const n = computed(() => pages.value.length)

// moving the focused element in the DOM blurs it: that must not drop the held page
let moving = false
function focusPage(id: string) {
  nextTick(() => {
    document.getElementById(`pg-${id}`)?.focus()
    moving = false
  })
}
function move(from: number, to: number) {
  pages.value = moveItem(pages.value, from, to)
}

function onKey(e: KeyboardEvent, i: number) {
  if (props.readonly) return
  const page = pages.value[i]!
  const step = reorderKey(e.key, i, n.value, held.value === page.id)
  if (step.kind === 'none') return
  e.preventDefault()
  switch (step.kind) {
    case 'grab':
      held.value = page.id
      heldFrom.value = [...pages.value]
      announcement.value = `Página ${i + 1} pega, posição ${i + 1} de ${n.value}. Use as setas para mover, Espaço para soltar e Esc para cancelar.`
      break
    case 'drop':
      held.value = null
      heldFrom.value = null
      announcement.value = `Página solta na posição ${i + 1} de ${n.value}. Salve a ordem para aplicar.`
      break
    case 'cancel': {
      const original = heldFrom.value!
      moving = true
      pages.value = original
      held.value = null
      heldFrom.value = null
      announcement.value = `Movimento cancelado. A página voltou à posição ${original.findIndex(p => p.id === page.id) + 1}.`
      focusPage(page.id)
      break
    }
    case 'move':
      moving = true
      move(i, step.to)
      announcement.value = `Posição ${step.to + 1} de ${n.value}.`
      focusPage(page.id)
      break
    case 'focus':
      focusPage(pages.value[step.to]!.id)
      break
  }
}
function onBlur(id: string) {
  // leaving a held page drops it where it is
  if (held.value === id && !moving) {
    held.value = null
    heldFrom.value = null
  }
}

// ----- dragging with the mouse ------------------------------------------------------
let dragFrom = -1
const dragOver = ref(-1)
function onDragStart(i: number) {
  dragFrom = i
}
function onDrop(i: number) {
  if (dragFrom >= 0 && dragFrom !== i) {
    move(dragFrom, i)
    announcement.value = `Página movida para a posição ${i + 1} de ${n.value}.`
  }
  dragFrom = -1
  dragOver.value = -1
}

function moveBy(i: number, delta: number) {
  move(i, i + delta)
  announcement.value = `Página movida para a posição ${i + delta + 1} de ${n.value}.`
}

function onReplace(e: Event, page: PageRow) {
  const input = e.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (file) emit('replace', page, file)
}
</script>

<template>
  <div class="page-grid">
    <p
      id="pg-help"
      class="hint"
    >
      Arraste as miniaturas ou, pelo teclado, foque uma página e pressione Espaço para pegá-la, as setas para mover e Espaço para soltar (Esc cancela).
    </p>
    <ol
      class="pages"
      aria-label="Páginas do capítulo"
    >
      <li
        v-for="(p, i) in pages"
        :key="p.id"
        :draggable="!readonly"
        :class="{ selected: selected.includes(p.id), held: held === p.id, over: dragOver === i }"
        @dragstart="onDragStart(i)"
        @dragover.prevent="dragOver = i"
        @dragleave="dragOver = -1"
        @drop.prevent="onDrop(i)"
      >
        <button
          :id="`pg-${p.id}`"
          type="button"
          class="thumb-btn"
          aria-roledescription="página reordenável"
          :aria-label="`Página ${i + 1} de ${n}`"
          aria-describedby="pg-help"
          :aria-pressed="held === p.id"
          :disabled="readonly"
          @keydown="onKey($event, i)"
          @blur="onBlur(p.id)"
        >
          <img
            :src="p.image.url"
            alt=""
            loading="lazy"
            draggable="false"
          >
          <span class="num">{{ i + 1 }}</span>
          <GripVertical
            v-if="!readonly"
            class="grip"
            :size="16"
            aria-hidden="true"
          />
        </button>
        <div class="page-meta">
          <label class="check">
            <input
              v-model="selected"
              type="checkbox"
              :value="p.id"
              :aria-label="`Selecionar página ${i + 1}`"
            >
            <span class="hint">{{ p.image.width }}×{{ p.image.height }} · {{ formatBytes(p.image.byteSize) }}</span>
          </label>
          <span
            v-if="!readonly"
            class="tools"
          >
            <button
              type="button"
              class="btn btn-ghost btn-sm btn-icon"
              :disabled="i === 0"
              :aria-label="`Mover página ${i + 1} para trás`"
              :title="`Mover página ${i + 1} para trás`"
              @click="moveBy(i, -1)"
            >
              <ArrowLeft
                :size="14"
                aria-hidden="true"
              />
            </button>
            <button
              type="button"
              class="btn btn-ghost btn-sm btn-icon"
              :disabled="i === pages.length - 1"
              :aria-label="`Mover página ${i + 1} para frente`"
              :title="`Mover página ${i + 1} para frente`"
              @click="moveBy(i, 1)"
            >
              <ArrowRight
                :size="14"
                aria-hidden="true"
              />
            </button>
            <label
              class="btn btn-ghost btn-sm btn-icon"
              :class="{ disabled: locked }"
              :title="`Substituir página ${i + 1}`"
            >
              <Replace
                :size="14"
                aria-hidden="true"
              />
              <input
                class="sr-only"
                type="file"
                :accept="ACCEPT_ATTR"
                :disabled="locked"
                :aria-label="`Substituir página ${i + 1}`"
                @change="onReplace($event, p)"
              >
            </label>
            <button
              type="button"
              class="btn btn-ghost btn-sm btn-icon danger"
              :disabled="locked"
              :aria-label="`Remover página ${i + 1}`"
              :title="`Remover página ${i + 1}`"
              @click="emit('remove', p)"
            >
              <Trash2
                :size="14"
                aria-hidden="true"
              />
            </button>
          </span>
        </div>
      </li>
    </ol>
    <p
      class="sr-only"
      aria-live="assertive"
    >
      {{ announcement }}
    </p>
  </div>
</template>

<style scoped>
.page-grid {
  display: grid;
  gap: var(--space-2);
}

.page-grid > .hint {
  margin: 0;
}

.pages {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(9rem, 1fr));
  gap: var(--space-3);
  margin: 0;
  padding: 0;
  list-style: none;
}

.pages li {
  display: grid;
  gap: var(--space-1-5);
  padding: var(--space-1-5);
  border: 2px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--surface);
}

.pages li.selected {
  border-color: var(--danger);
}

.pages li.over {
  border-style: dashed;
  border-color: var(--accent);
}

.pages li.held {
  border-color: var(--accent);
  box-shadow: var(--shadow-lg);
  transform: scale(1.03);
}

.thumb-btn {
  position: relative;
  display: block;
  padding: 0;
  border: 0;
  border-radius: var(--radius-sm);
  background: var(--surface-2);
  cursor: grab;
}

.thumb-btn:disabled {
  cursor: default;
}

.thumb-btn img {
  display: block;
  width: 100%;
  aspect-ratio: 2 / 3;
  border-radius: var(--radius-sm);
  object-fit: cover;
}

.num {
  position: absolute;
  bottom: var(--space-1);
  left: var(--space-1);
  min-width: 1.5rem;
  padding: 0 var(--space-1);
  border-radius: var(--radius-xs);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
  color: var(--fg);
  font-size: var(--text-xs);
  font-weight: var(--weight-bold);
  text-align: center;
}

.grip {
  position: absolute;
  top: var(--space-1);
  right: var(--space-1);
  border-radius: var(--radius-xs);
  background: var(--surface);
  color: var(--muted);
}

.page-meta {
  display: grid;
  gap: var(--space-1);
}

.check {
  display: flex;
  align-items: center;
  gap: var(--space-1-5);
  min-width: 0;
}

.check .hint {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tools {
  display: flex;
  justify-content: space-between;
}

.tools .disabled {
  opacity: 0.5;
  pointer-events: none;
}

.tools .danger {
  color: var(--danger);
}
</style>
