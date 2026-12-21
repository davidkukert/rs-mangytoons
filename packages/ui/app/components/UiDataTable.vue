<script setup lang="ts" generic="T extends object">
import type { Component } from 'vue'
import { ArrowDown, ArrowUp, ArrowUpDown, Rows3, Rows4 } from 'lucide-vue-next'

/**
 * Data table: header that stays in view while the page scrolls (wide
 * screens), sortable columns (the parent sorts, usually on the server),
 * comfortable/compact density, row selection for bulk actions, loading
 * skeleton and an empty state.
 *
 * Cells show `row[column.key]` unless a `#cell-<key>="{ row }"` slot is given.
 * `#bulk="{ count, clear }"` appears while rows are selected; `#toolbar` sits
 * next to the density switch; `#footer` goes below (pagination, "load more").
 */
const props = withDefaults(defineProps<{
  columns: UiColumn[]
  rows: T[]
  /** unique id of a row */
  rowKey: (row: T) => string
  /** accessible name of the table */
  label: string
  loading?: boolean
  skeletonRows?: number
  selectable?: boolean
  /** accessible name of a row's checkbox */
  selectLabel?: (row: T) => string
  rowClass?: (row: T) => string | undefined
  /** show the density switch */
  densityToggle?: boolean
  emptyTitle?: string
  emptyDescription?: string
  emptyIcon?: Component
}>(), {
  loading: false,
  skeletonRows: 6,
  selectable: false,
  selectLabel: undefined,
  rowClass: undefined,
  densityToggle: true,
  emptyTitle: 'Nada por aqui',
  emptyDescription: undefined,
  emptyIcon: undefined,
})

const sort = defineModel<UiSort | null>('sort', { default: null })
const selected = defineModel<string[]>('selected', { default: () => [] })
const density = defineModel<UiDensity>('density', { default: 'comfortable' })

const slots = defineSlots<{
  [key: `cell-${string}`]: (p: { row: T }) => unknown
  bulk?: (p: { count: number, clear: () => void }) => unknown
  toolbar?: () => unknown
  footer?: () => unknown
  empty?: () => unknown
}>()

const keys = computed(() => props.rows.map(props.rowKey))
const allSelected = computed(() => keys.value.length > 0 && keys.value.every(k => selected.value.includes(k)))
const someSelected = computed(() => !allSelected.value && keys.value.some(k => selected.value.includes(k)))
function toggleAll() {
  selected.value = allSelected.value ? [] : [...keys.value]
}
function toggle(key: string, on: boolean) {
  selected.value = on ? [...selected.value, key] : selected.value.filter(k => k !== key)
}
function clear() {
  selected.value = []
}

function sortBy(col: UiColumn) {
  const current = sort.value?.key === col.key ? sort.value.dir : null
  const dir = current ? (current === 'asc' ? 'desc' : 'asc') : (col.sortDir ?? 'asc')
  sort.value = { key: col.key, dir }
}
function ariaSort(col: UiColumn) {
  if (!col.sortable) return undefined
  if (sort.value?.key !== col.key) return 'none'
  return sort.value.dir === 'asc' ? 'ascending' : 'descending'
}

function cell(row: T, key: string): unknown {
  return (row as Record<string, unknown>)[key]
}

const showSkeleton = computed(() => props.loading && !props.rows.length)
const empty = computed(() => !props.loading && !props.rows.length)
const span = computed(() => props.columns.length + (props.selectable ? 1 : 0))
</script>

<template>
  <div
    class="ui-data-table"
    :class="[`density-${density}`, { refreshing: loading && rows.length }]"
  >
    <div
      v-if="slots.toolbar || densityToggle"
      class="ui-dt-toolbar"
    >
      <div class="ui-dt-toolbar-start">
        <slot name="toolbar" />
      </div>
      <button
        v-if="densityToggle"
        type="button"
        class="btn btn-ghost btn-sm"
        :aria-pressed="density === 'compact'"
        @click="density = density === 'compact' ? 'comfortable' : 'compact'"
      >
        <component
          :is="density === 'compact' ? Rows4 : Rows3"
          :size="16"
          aria-hidden="true"
        />
        Compacta
      </button>
    </div>

    <div
      v-if="selectable && selected.length && slots.bulk"
      class="ui-dt-bulk"
      role="region"
      aria-label="Ações em massa"
    >
      <slot
        name="bulk"
        :count="selected.length"
        :clear="clear"
      />
    </div>

    <div class="ui-dt-frame">
      <table
        class="ui-dt"
        :aria-label="label"
        :aria-busy="loading || undefined"
      >
        <thead>
          <tr>
            <th
              v-if="selectable"
              class="ui-dt-check"
              scope="col"
            >
              <input
                type="checkbox"
                :checked="allSelected"
                :indeterminate="someSelected"
                :disabled="!rows.length"
                aria-label="Selecionar todas"
                @change="toggleAll"
              >
            </th>
            <th
              v-for="col in columns"
              :key="col.key"
              scope="col"
              :aria-sort="ariaSort(col)"
              :class="`align-${col.align ?? 'start'}`"
              :style="col.width ? { width: col.width } : undefined"
            >
              <button
                v-if="col.sortable"
                type="button"
                class="ui-dt-sort"
                @click="sortBy(col)"
              >
                <span :class="{ 'sr-only': col.hideLabel }">{{ col.label }}</span>
                <component
                  :is="sort?.key !== col.key ? ArrowUpDown : sort.dir === 'asc' ? ArrowUp : ArrowDown"
                  class="ui-dt-sort-icon"
                  :class="{ active: sort?.key === col.key }"
                  :size="14"
                  aria-hidden="true"
                />
              </button>
              <span
                v-else
                :class="{ 'sr-only': col.hideLabel }"
              >{{ col.label }}</span>
            </th>
          </tr>
        </thead>
        <tbody v-if="showSkeleton">
          <tr
            v-for="n in skeletonRows"
            :key="n"
            aria-hidden="true"
          >
            <td
              v-for="c in span"
              :key="c"
            >
              <span class="skeleton ui-dt-skeleton" />
            </td>
          </tr>
        </tbody>
        <tbody v-else-if="empty">
          <tr>
            <td
              :colspan="span"
              class="ui-dt-empty"
            >
              <slot name="empty">
                <UiEmptyState
                  :title="emptyTitle"
                  :description="emptyDescription"
                  :icon="emptyIcon"
                  compact
                />
              </slot>
            </td>
          </tr>
        </tbody>
        <tbody v-else>
          <tr
            v-for="(row, i) in rows"
            :key="keys[i]"
            :class="[rowClass?.(row), { selected: selectable && selected.includes(keys[i]!) }]"
          >
            <td
              v-if="selectable"
              class="ui-dt-check"
            >
              <input
                type="checkbox"
                :checked="selected.includes(keys[i]!)"
                :aria-label="selectLabel ? selectLabel(row) : 'Selecionar linha'"
                @change="toggle(keys[i]!, ($event.target as HTMLInputElement).checked)"
              >
            </td>
            <td
              v-for="col in columns"
              :key="col.key"
              :class="`align-${col.align ?? 'start'}`"
            >
              <slot
                :name="`cell-${col.key}`"
                :row="row"
              >
                {{ cell(row, col.key) }}
              </slot>
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <div
      v-if="slots.footer"
      class="ui-dt-footer"
    >
      <slot name="footer" />
    </div>
  </div>
</template>

<style>
.ui-data-table {
  --ui-dt-pad-y: var(--space-2);
  --ui-dt-pad-x: var(--space-3);

  display: grid;
  gap: var(--space-3);
  min-width: 0;
}

.ui-data-table.density-comfortable {
  --ui-dt-pad-y: var(--space-3);
}

.ui-data-table.density-compact {
  --ui-dt-pad-y: var(--space-1);
}

.ui-dt-toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
}

.ui-dt-toolbar-start {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-2);
  color: var(--muted);
  font-size: var(--text-sm);
}

.ui-dt-bulk {
  position: sticky;
  top: calc(var(--ui-dt-sticky-top, var(--space-0)) + var(--space-2));
  z-index: calc(var(--z-sticky) + 1);
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-3);
  border: var(--border-width) solid var(--accent);
  border-radius: var(--radius-md);
  background: var(--accent-soft);
  color: var(--accent-soft-fg);
  box-shadow: var(--shadow-md);
}

/* `overflow: clip` keeps the rounded corners without becoming a scroll
   container, so the header can stick to the page while it scrolls */
.ui-dt-frame {
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface);
  overflow: clip;
}

.ui-dt {
  width: 100%;
  border-collapse: separate;
  border-spacing: 0;
}

.ui-dt th,
.ui-dt td {
  padding: var(--ui-dt-pad-y) var(--ui-dt-pad-x);
  border-bottom: var(--border-width) solid var(--border);
  text-align: left;
  vertical-align: middle;
}

.ui-dt th {
  position: sticky;
  top: var(--ui-dt-sticky-top, var(--space-0));
  z-index: var(--z-sticky);
  padding-block: var(--space-2);
  background: var(--surface-2);
  color: var(--muted);
  font-size: var(--text-xs);
  font-weight: var(--weight-semibold);
  letter-spacing: var(--tracking-wide);
  text-transform: uppercase;
  white-space: nowrap;
}

.ui-dt tbody tr:last-child td {
  border-bottom: 0;
}

.ui-dt .align-end {
  text-align: right;
  font-variant-numeric: tabular-nums;
}

.ui-dt .align-center {
  text-align: center;
}

.ui-dt-check {
  width: 2.5rem;
}

.ui-dt-check input {
  display: block;
  width: 1rem;
  height: 1rem;
  accent-color: var(--accent);
}

.ui-dt-sort {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  padding: 0;
  border: 0;
  background: none;
  color: inherit;
  font: inherit;
  letter-spacing: inherit;
  text-transform: inherit;
  cursor: pointer;
}

.ui-dt-sort-icon {
  opacity: 0.5;
}

.ui-dt-sort-icon.active {
  opacity: 1;
  color: var(--accent);
}

.ui-dt-sort:hover {
  color: var(--fg);
}

.ui-dt tbody tr.selected td {
  background: var(--accent-soft);
}

.ui-dt-skeleton {
  height: 0.875rem;
  border-radius: var(--radius-xs);
}

.ui-dt-empty {
  padding: var(--space-8) var(--space-4);
}

/* links in cells: no default underline, underline on hover */
.ui-dt a {
  color: var(--fg);
  font-weight: var(--weight-semibold);
  text-decoration: none;
}

.ui-dt a:hover {
  color: var(--accent);
  text-decoration: underline;
}

.ui-dt tbody tr:hover td {
  background: var(--surface-2);
}

/* reloading keeps the current rows on screen, dimmed */
.ui-data-table.refreshing tbody {
  opacity: 0.55;
  transition: opacity var(--duration-fast) var(--ease-out);
}

.ui-dt-footer {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  color: var(--muted);
  font-size: var(--text-sm);
}

/* narrow screens: the table scrolls sideways instead (the header no longer sticks) */
@media (width < 768px) {
  .ui-dt-frame {
    overflow-x: auto;
  }

  .ui-dt th {
    position: static;
  }

  .ui-dt td {
    white-space: nowrap;
  }
}
</style>
