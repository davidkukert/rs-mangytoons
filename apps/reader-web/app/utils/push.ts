/** The public key of the site as the browser wants it. */
export function keyBytes(key: string): Uint8Array<ArrayBuffer> {
  const text = atob(key.replaceAll('-', '+').replaceAll('_', '/'))
  return Uint8Array.from(text, c => c.charCodeAt(0))
}

export function sameKey(used: ArrayBuffer | null, key: string): boolean {
  if (!used) return false
  const a = new Uint8Array(used)
  const b = keyBytes(key)
  return a.length === b.length && a.every((v, i) => v === b[i])
}

/** What to do when push can't be turned on. */
export const PUSH_HELP = {
  unsupported: 'Este navegador não recebe avisos. No iPhone e no iPad, adicione o Mangytoons à tela de início e abra por lá.',
  denied: 'O navegador está bloqueando os avisos. Libere as notificações deste site nas configurações dele.',
  brave: 'O Brave bloqueia os avisos por padrão. Em Configurações, Privacidade e segurança, ligue “Usar serviços do Google para mensagens push” e reabra o navegador.',
  failed: 'O navegador não conseguiu ligar os avisos. Tente de novo mais tarde.',
  reload: 'Recarregue a página e tente de novo.',
}
