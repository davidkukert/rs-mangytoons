/** Shares the current page: the system sheet on phones, the clipboard elsewhere. */
export function useShare() {
  const toast = useUiToast()
  return async (title: string) => {
    const url = window.location.href
    if (navigator.share && matchMedia('(pointer: coarse)').matches) {
      await navigator.share({ title, url }).catch(() => undefined)
      return
    }
    try {
      await navigator.clipboard.writeText(url)
      toast.push({ title: 'Link copiado', description: 'Cole onde quiser para compartilhar.', tone: 'ok' })
    }
    catch {
      toast.push({ title: 'Não foi possível copiar o link', description: url, tone: 'warn' })
    }
  }
}
