<script setup lang="ts" generic="T extends { id: string, title: string }">
import { ArrowDown, ArrowUp } from 'lucide-vue-next'
import { moveItem } from '~/utils/reorder'

/**
 * Rows in an order chosen by the operator, moved with the arrow buttons. The
 * content of each row goes in the default slot and its actions in `actions`.
 */
const props = defineProps<{
  label: string
  disabled?: boolean
  /** on narrow screens, put the actions below the content (buttons with text) */
  stackActions?: boolean
}>()
const items = defineModel<T[]>({ required: true })
const announcement = ref('')
const uid = useId()

function move(i: number, delta: -1 | 1) {
  const to = i + delta
  if (props.disabled || to < 0 || to >= items.value.length) return
  const item = items.value[i]!
  items.value = moveItem(items.value, i, to)
  announcement.value = `${item.title}: posição ${to + 1} de ${items.value.length}.`
  // moving the row in the page drops the focus of its button
  nextTick(() => document.getElementById(`${uid}-${item.id}-${delta}`)?.focus())
}
</script>

<template>
  <div>
    <ol
      class="rows"
      :class="{ stack: stackActions }"
      :aria-label="label"
    >
      <li
        v-for="(item, i) in items"
        :key="item.id"
      >
        <span class="move">
          <button
            :id="`${uid}-${item.id}--1`"
            class="btn btn-ghost btn-icon btn-sm"
            type="button"
            :aria-label="`Subir ${item.title}`"
            :aria-disabled="disabled || i === 0"
            @click="move(i, -1)"
          >
            <ArrowUp
              :size="16"
              aria-hidden="true"
            />
          </button>
          <button
            :id="`${uid}-${item.id}-1`"
            class="btn btn-ghost btn-icon btn-sm"
            type="button"
            :aria-label="`Descer ${item.title}`"
            :aria-disabled="disabled || i === items.length - 1"
            @click="move(i, 1)"
          >
            <ArrowDown
              :size="16"
              aria-hidden="true"
            />
          </button>
        </span>
        <div class="content">
          <slot
            :item="item"
            :index="i"
          />
        </div>
        <div class="actions">
          <slot
            name="actions"
            :item="item"
            :index="i"
          />
        </div>
      </li>
    </ol>
    <p
      class="sr-only"
      role="status"
    >
      {{ announcement }}
    </p>
  </div>
</template>

<style scoped>
.rows {
  margin: 0;
  padding: 0;
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface);
  list-style: none;
}

.rows li {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) auto;
  gap: var(--space-3);
  align-items: center;
  padding: var(--space-2) var(--space-3);
}

.rows li + li {
  border-top: var(--border-width) solid var(--border);
}

.move {
  display: flex;
}

.move [aria-disabled='true'] {
  opacity: 0.4;
}

.actions {
  display: flex;
  gap: var(--space-2);
  justify-content: flex-end;
}

@media (width < 640px) {
  .move {
    flex-direction: column;
  }

  .rows.stack li {
    grid-template-columns: auto minmax(0, 1fr);
  }

  .stack .actions {
    grid-column: 2;
    justify-content: flex-start;
  }
}
</style>
