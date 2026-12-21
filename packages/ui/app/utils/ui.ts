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
