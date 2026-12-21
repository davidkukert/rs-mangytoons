import type { Component } from 'vue'

export interface UiToastMessage {
  id: number
  title: string
  description?: string
  tone: 'ok' | 'danger' | 'info' | 'warn'
  icon?: Component
  /** milliseconds; errors stay longer by default */
  duration: number
}

let next = 1

/** Queue of transient notifications rendered by <UiToastHost>. */
export function useUiToast() {
  const toasts = useState<UiToastMessage[]>('ui-toasts', () => [])

  function push(t: Omit<UiToastMessage, 'id' | 'duration' | 'tone'> & Partial<Pick<UiToastMessage, 'duration' | 'tone'>>) {
    const tone = t.tone ?? 'info'
    toasts.value = [...toasts.value, { ...t, tone, duration: t.duration ?? (tone === 'danger' ? 8000 : 4000), id: next++ }]
  }

  function dismiss(id: number) {
    toasts.value = toasts.value.filter(t => t.id !== id)
  }

  return {
    toasts,
    push,
    dismiss,
    success: (title: string, description?: string) => push({ title, description, tone: 'ok' }),
    error: (title: string, description?: string) => push({ title, description, tone: 'danger' }),
    info: (title: string, description?: string) => push({ title, description, tone: 'info' }),
  }
}
