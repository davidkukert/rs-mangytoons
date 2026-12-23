/** Shares the current page: the system sheet on phones, the clipboard elsewhere. */
export function useShare() {
  const toast = useUiToast()
  const siteUrl = useSiteUrl()
  return async (title: string) => {
    const { pathname, search, hash } = window.location
    const url = siteUrl(`${pathname}${search}${hash}`)
    if (isApp()) return native('share', { title, url })
    if (navigator.share && matchMedia('(pointer: coarse)').matches) {
      await navigator.share({ title, url }).catch(() => undefined)
      return
    }
    try {
      await copyText(url)
      toast.push({ title: 'Link copiado', description: 'Cole onde quiser para compartilhar.', tone: 'ok' })
    }
    catch {
      toast.push({ title: 'Não foi possível copiar o link', description: url, tone: 'warn' })
    }
  }
}
