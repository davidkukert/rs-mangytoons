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
 *
 * On phones each row becomes a card: the first labelled column is its title and
 * the others show their label beside the value. The explicit ARIA roles keep it
 * a table for screen readers when the CSS changes `display`.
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

/** the column that titles a card on phones */
const leadKey = computed(() => props.columns.find(c => !c.hideLabel)?.key)
function cellClass(col: UiColumn, i: number) {
  return [`align-${col.align ?? 'start'}`, {
    'ui-dt-lead': col.key === leadKey.value,
    'ui-dt-media': !!col.hideLabel && i === 0,
    'ui-dt-block': col.block,
  }]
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
        role="table"
        :aria-label="label"
        :aria-busy="loading || undefined"
      >
        <thead role="rowgroup">
          <tr role="row">
            <th
              v-if="selectable"
              class="ui-dt-check"
              scope="col"
              role="columnheader"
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
              role="columnheader"
              :aria-sort="ariaSort(col)"
              :class="[`align-${col.align ?? 'start'}`, { 'ui-dt-sortable': col.sortable }]"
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
        <tbody
          v-else-if="empty"
          role="rowgroup"
        >
          <tr role="row">
            <td
              role="cell"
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
        <tbody
          v-else
          role="rowgroup"
        >
          <tr
            v-for="(row, i) in rows"
            :key="keys[i]"
            role="row"
            :class="[rowClass?.(row), { selected: selectable && selected.includes(keys[i]!) }]"
          >
            <td
              v-if="selectable"
              class="ui-dt-check"
              role="cell"
            >
              <input
                type="checkbox"
                :checked="selected.includes(keys[i]!)"
                :aria-label="selectLabel ? selectLabel(row) : 'Selecionar linha'"
                @change="toggle(keys[i]!, ($event.target as HTMLInputElement).checked)"
              >
            </td>
            <td
              v-for="(col, c) in columns"
              :key="col.key"
              role="cell"
              :class="cellClass(col, c)"
              :data-label="col.hideLabel || col.key === leadKey ? undefined : col.label"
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
  position: relative; /* holds the .sr-only texts, or they would widen the page */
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
  color: var(--accent-text);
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
  color: var(--accent-text);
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

/* phones: one card per row */
@media (width < 640px) {
  .ui-dt,
  .ui-dt thead,
  .ui-dt tbody,
  .ui-dt td {
    display: block;
  }

  .ui-dt-frame {
    overflow: clip;
  }

  .ui-dt td {
    position: relative;
    padding: var(--space-0-5) 0;
    border: 0;
    white-space: normal;
    overflow-wrap: anywhere;
  }

  .ui-dt .align-end,
  .ui-dt .align-center {
    text-align: left;
  }

  /* what is left of the header: select all and the sortable columns */
  .ui-dt thead tr {
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--space-4);
    padding-inline: var(--ui-dt-pad-x);
    background: var(--surface-2);
  }

  .ui-dt thead th {
    padding-inline: 0;
    border: 0;
  }

  .ui-dt thead th:not(.ui-dt-sortable, .ui-dt-check) {
    display: none;
  }

  /* nothing left to show: an empty header row would only confuse */
  .ui-dt thead:not(:has(.ui-dt-sortable, .ui-dt-check)) {
    display: none;
  }

  .ui-dt tbody tr {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    padding: var(--space-3) var(--ui-dt-pad-x);
  }

  .ui-dt tbody tr + tr {
    border-top: var(--border-width) solid var(--border);
  }

  .ui-dt tbody tr:hover td {
    background: none;
  }

  .ui-dt tbody tr:has(> .ui-dt-media) {
    grid-template-columns: auto minmax(0, 1fr);
    column-gap: var(--space-3);
  }

  .ui-dt tbody tr:has(> .ui-dt-media) > td:not(.ui-dt-media, .ui-dt-lead, .ui-dt-check) {
    grid-column: 1 / -1;
  }

  .ui-dt tbody tr.selected {
    background: var(--accent-soft);
  }

  .ui-dt tbody .ui-dt-check {
    position: absolute;
    top: var(--space-3);
    right: var(--ui-dt-pad-x);
    grid-column: auto;
    z-index: var(--z-raised);
    width: auto;
  }

  .ui-dt td[data-label] {
    padding-left: calc(var(--space-20) + var(--space-6) + var(--space-1));
  }

  .ui-dt td[data-label]::before {
    content: attr(data-label);
    position: absolute;
    left: 0;
    color: var(--muted);
    font-size: var(--text-sm);
  }

  .ui-dt td.ui-dt-block {
    padding-left: 0;
  }

  .ui-dt td.ui-dt-block::before {
    position: static;
    display: block;
  }

  .ui-dt .ui-dt-lead {
    align-self: center;
    padding-bottom: var(--space-1);
    font-weight: var(--weight-semibold);
  }

  .ui-dt tbody tr:has(> .ui-dt-check) .ui-dt-lead {
    padding-right: var(--space-8);
  }
}
</style>
