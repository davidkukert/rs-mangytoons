/** Sections of the panel and the permission each one requires. */
export interface NavItem {
  to: string
  label: string
  /** Any of these permissions grants access. */
  anyOf: string[]
}

export const NAV_ITEMS: NavItem[] = [
  { to: '/', label: 'Painel', anyOf: ['dashboard.read'] },
  { to: '/obras', label: 'Obras', anyOf: ['works.manage', 'chapters.manage'] },
  { to: '/criadores', label: 'Autores e artistas', anyOf: ['taxonomy.manage'] },
  { to: '/taxonomias', label: 'Gêneros, categorias e tags', anyOf: ['taxonomy.manage'] },
  { to: '/usuarios', label: 'Usuários', anyOf: ['users.read'] },
  { to: '/cargos', label: 'Cargos e permissões', anyOf: ['roles.manage'] },
  { to: '/auditoria', label: 'Auditoria', anyOf: ['audit.read'] },
]

export function allowedNav(permissions: readonly string[]): NavItem[] {
  return NAV_ITEMS.filter(i => i.anyOf.some(p => permissions.includes(p)))
}

/** Permission required by a route path (most specific section wins). */
export function requiredFor(path: string): string[] | null {
  const match = NAV_ITEMS
    .filter(i => i.to === '/' ? path === '/' : path === i.to || path.startsWith(`${i.to}/`))
    .sort((a, b) => b.to.length - a.to.length)[0]
  return match?.anyOf ?? null
}

/** First section the user may open (landing page after login). */
export function homeFor(permissions: readonly string[]): string {
  return allowedNav(permissions)[0]?.to ?? '/sem-acesso'
}
