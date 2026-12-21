export interface ConfirmRequest {
  title: string
  message: string
  confirmLabel?: string
  danger?: boolean
  /** Text the operator must type to enable the button (irreversible actions). */
  typeToConfirm?: string
}

interface Pending extends ConfirmRequest {
  resolve: (ok: boolean) => void
}

/** Promise-based confirmation dialog for sensitive actions. */
export function useConfirm() {
  const pending = useState<Pending | null>('confirm', () => null)
  function confirm(req: ConfirmRequest): Promise<boolean> {
    pending.value?.resolve(false)
    return new Promise((resolve) => {
      pending.value = { ...req, resolve }
    })
  }
  function answer(ok: boolean) {
    pending.value?.resolve(ok)
    pending.value = null
  }
  return { pending, confirm, answer }
}
