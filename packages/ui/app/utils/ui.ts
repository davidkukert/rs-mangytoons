import type { Component, ComputedRef, InjectionKey } from 'vue'
import type { RouteLocationRaw } from 'vue-router'

/** Wiring that UiField provides to the control inside it. */
export interface UiFieldContext {
  id: ComputedRef<string>
  describedBy: ComputedRef<string | undefined>
  invalid: ComputedRef<boolean>
  required: ComputedRef<boolean>
}

export const uiFieldKey: InjectionKey<UiFieldContext> = Symbol('ui-field')

export type UiTone = 'neutral' | 'accent' | 'ok' | 'warn' | 'danger' | 'info'

export interface UiOption<T extends string | number = string> {
  value: T
  label: string
  disabled?: boolean
}

export interface UiMenuEntry {
  label: string
  icon?: Component
  /** navigates on select */
  to?: RouteLocationRaw
  /** called on select */
  onSelect?: () => void
  danger?: boolean
  disabled?: boolean
  /** draws a separator above this entry */
  separated?: boolean
  /** section title shown above this entry (after the separator) */
  heading?: string
  /** makes it a checkable item (e.g. the active theme); shows a check mark */
  checked?: boolean
}

export interface UiTab {
  value: string
  label: string
  icon?: Component
  count?: number
}

/** A column of UiDataTable. Cells render `row[key]` unless a `#cell-<key>` slot is given. */
export interface UiColumn {
  key: string
  label: string
  /** the table can be sorted by this column (the parent does the sorting) */
  sortable?: boolean
  /** direction of the first click on this column (default: ascending) */
  sortDir?: UiSortDir
  align?: 'start' | 'end' | 'center'
  /** CSS width, e.g. '6rem' */
  width?: string
  /** the label is only for screen readers (e.g. a thumbnail column) */
  hideLabel?: boolean
  /** on phones, the label goes above the value, which gets the whole width */
  block?: boolean
}

export type UiSortDir = 'asc' | 'desc'
export interface UiSort {
  key: string
  dir: UiSortDir
}

export type UiDensity = 'compact' | 'comfortable'
