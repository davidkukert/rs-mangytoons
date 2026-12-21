export interface Toast {
  id: number
  kind: 'ok' | 'error'
  text: string
}

let next = 1

/** Operation feedback shown in the corner (announced to screen readers). */
export function useToast() {
  const toasts = useState<Toast[]>('toasts', () => [])
  function push(kind: Toast['kind'], text: string) {
    const id = next++
    // keep the newest few on screen
    toasts.value = [...toasts.value, { id, kind, text }].slice(-4)
    setTimeout(() => dismiss(id), kind === 'error' ? 8000 : 4000)
  }
  function dismiss(id: number) {
    toasts.value = toasts.value.filter(t => t.id !== id)
  }
  return {
    toasts,
    dismiss,
    ok: (text: string) => push('ok', text),
    error: (e: unknown) => push('error', errorMessage(e)),
  }
}

/** Runs an action with success/error feedback; returns whether it succeeded. */
export async function withFeedback(action: () => Promise<unknown>, success: string): Promise<boolean> {
  const toast = useToast()
  try {
    await action()
    toast.ok(success)
    return true
  }
  catch (e) {
    toast.error(e)
    return false
  }
}
