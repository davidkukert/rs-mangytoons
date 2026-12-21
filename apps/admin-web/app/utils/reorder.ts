/** Returns a copy of `list` with the item at `from` moved to `to`. */
export function moveItem<T>(list: readonly T[], from: number, to: number): T[] {
  const out = [...list]
  if (from < 0 || from >= out.length) return out
  const target = Math.max(0, Math.min(out.length - 1, to))
  const [item] = out.splice(from, 1)
  out.splice(target, 0, item as T)
  return out
}

/** Whether two id lists differ in order or content. */
export function orderChanged(a: readonly string[], b: readonly string[]): boolean {
  return a.length !== b.length || a.some((v, i) => v !== b[i])
}

/**
 * Keyboard reordering of a list ("grab, move, drop"): what a key does to the
 * item at `index` of `count` items, given whether an item is held.
 */
export type ReorderStep
  = | { kind: 'grab' }
    | { kind: 'drop' }
    | { kind: 'cancel' }
    | { kind: 'move', to: number }
    | { kind: 'focus', to: number }
    | { kind: 'none' }

export function reorderKey(key: string, index: number, count: number, holding: boolean): ReorderStep {
  const back = key === 'ArrowLeft' || key === 'ArrowUp'
  const forward = key === 'ArrowRight' || key === 'ArrowDown'
  if (key === ' ' || key === 'Enter') return { kind: holding ? 'drop' : 'grab' }
  if (key === 'Escape') return holding ? { kind: 'cancel' } : { kind: 'none' }
  let to: number
  if (back) to = index - 1
  else if (forward) to = index + 1
  else if (key === 'Home') to = 0
  else if (key === 'End') to = count - 1
  else return { kind: 'none' }
  to = Math.max(0, Math.min(count - 1, to))
  if (to === index) return { kind: 'none' }
  return holding ? { kind: 'move', to } : { kind: 'focus', to }
}

export interface PublishCheck {
  label: string
  ok: boolean
  /** a failed blocking check keeps "Publicar" disabled */
  blocking: boolean
}

/** What to verify before publishing a chapter. */
export function publishChecks(s: { pages: number, orderSaved: boolean, uploading: boolean, fieldsSaved: boolean, workPublished: boolean }): PublishCheck[] {
  return [
    { label: s.pages ? `${s.pages} página(s) enviada(s)` : 'Envie as páginas do capítulo', ok: s.pages > 0, blocking: true },
    { label: s.orderSaved ? 'Ordem das páginas salva' : 'Salve (ou desfaça) a nova ordem das páginas', ok: s.orderSaved, blocking: true },
    { label: s.uploading ? 'Termine ou limpe os envios pendentes' : 'Nenhum envio pendente', ok: !s.uploading, blocking: true },
    { label: s.fieldsSaved ? 'Dados do capítulo salvos' : 'Salve os dados do capítulo', ok: s.fieldsSaved, blocking: true },
    {
      label: s.workPublished ? 'A obra está publicada' : 'A obra ainda não está publicada: o capítulo só aparece aos leitores depois dela',
      ok: s.workPublished,
      blocking: false,
    },
  ]
}
