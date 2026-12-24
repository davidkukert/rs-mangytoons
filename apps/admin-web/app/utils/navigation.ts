import type { Component } from 'vue'
import { BadgeCheck, BookOpen, ChartColumn, Copyright, DatabaseZap, FileText, Flag, GalleryHorizontalEnd, Handshake, LayoutDashboard, LockKeyhole, Megaphone, PenTool, ScrollText, Send, ShieldCheck, Tags, Users, UsersRound } from 'lucide-vue-next'

/** Sections of the panel and the permission each one requires. */
export interface NavItem {
  to: string
  label: string
  icon: Component
  /** sidebar group (those without one sit on top) */
  group?: NavGroup
  /** Any of these permissions grants access. */
  anyOf: string[]
}

export type NavGroup = 'Conteúdo' | 'Pessoas' | 'Sistema'
export const NAV_GROUPS: NavGroup[] = ['Conteúdo', 'Pessoas', 'Sistema']

export const NAV_ITEMS: NavItem[] = [
  { to: '/', label: 'Painel', icon: LayoutDashboard, anyOf: ['dashboard.read'] },
  { to: '/meu-grupo', label: 'Meu grupo', icon: Handshake, anyOf: ['group'] },
  { to: '/estatisticas', label: 'Estatísticas', icon: ChartColumn, anyOf: ['stats.view'] },
  { to: '/obras', label: 'Obras', icon: BookOpen, group: 'Conteúdo', anyOf: ['works.manage', 'chapters.manage'] },
  { to: '/criadores', label: 'Autores e artistas', icon: PenTool, group: 'Conteúdo', anyOf: ['taxonomy.manage'] },
  { to: '/grupos', label: 'Grupos', icon: UsersRound, group: 'Conteúdo', anyOf: ['groups.manage'] },
  { to: '/taxonomias', label: 'Gêneros, categorias e tags', icon: Tags, group: 'Conteúdo', anyOf: ['taxonomy.manage'] },
  { to: '/vitrine', label: 'Vitrine', icon: GalleryHorizontalEnd, group: 'Conteúdo', anyOf: ['showcase.manage'] },
  { to: '/anuncios', label: 'Anúncios', icon: Megaphone, group: 'Conteúdo', anyOf: ['ads.manage'] },
  { to: '/relatos', label: 'Relatos', icon: Flag, group: 'Conteúdo', anyOf: ['reports.manage', 'comments.moderate'] },
  { to: '/direitos-autorais', label: 'Direitos autorais', icon: Copyright, group: 'Conteúdo', anyOf: ['copyright.manage'] },
  { to: '/paginas', label: 'Páginas do site', icon: FileText, group: 'Conteúdo', anyOf: ['pages.manage'] },
  { to: '/usuarios', label: 'Usuários', icon: Users, group: 'Pessoas', anyOf: ['users.read'] },
  { to: '/assinaturas', label: 'Vendas e doações', icon: BadgeCheck, group: 'Pessoas', anyOf: ['billing.manage'] },
  { to: '/cargos', label: 'Cargos e permissões', icon: ShieldCheck, group: 'Pessoas', anyOf: ['roles.manage'] },
  { to: '/fontes', label: 'Fontes de dados', icon: DatabaseZap, group: 'Sistema', anyOf: ['sources.manage'] },
  { to: '/envios', label: 'Envios', icon: Send, group: 'Sistema', anyOf: ['deliveries.manage'] },
  { to: '/seguranca', label: 'Segurança', icon: LockKeyhole, group: 'Sistema', anyOf: ['security.manage'] },
  { to: '/auditoria', label: 'Auditoria', icon: ScrollText, group: 'Sistema', anyOf: ['audit.read'] },
]

export function allowedNav(permissions: readonly string[]): NavItem[] {
  return NAV_ITEMS.filter(i => i.anyOf.some(p => permissions.includes(p)))
}

/** The allowed sections in sidebar groups (ungrouped first, empty groups left out). */
export function navSections(permissions: readonly string[]): { group: NavGroup | null, items: NavItem[] }[] {
  const allowed = allowedNav(permissions)
  const top = allowed.filter(i => !i.group)
  const sections = NAV_GROUPS
    .map(group => ({ group, items: allowed.filter(i => i.group === group) }))
    .filter(s => s.items.length)
  return [...(top.length ? [{ group: null, items: top }] : []), ...sections]
}

/** The section a path belongs to (most specific wins). */
export function sectionFor(path: string): NavItem | null {
  return NAV_ITEMS
    .filter(i => i.to === '/' ? path === '/' : path === i.to || path.startsWith(`${i.to}/`))
    .sort((a, b) => b.to.length - a.to.length)[0] ?? null
}

/** Permission required by a route path (most specific section wins). */
export function requiredFor(path: string): string[] | null {
  return sectionFor(path)?.anyOf ?? null
}

/** First section the user may open (landing page after login). */
export function homeFor(permissions: readonly string[]): string {
  return allowedNav(permissions)[0]?.to ?? '/sem-acesso'
}

/** Readable names of the built-in roles; custom roles show their key. */
export const ROLE_LABEL: Record<string, string> = {
  admin: 'Administrador',
  editor: 'Editor',
  moderator: 'Moderador',
  reader: 'Leitor',
}

/** The most relevant role first, without "Leitor" when there is another one. */
export function roleSummary(roles: readonly string[]): string {
  const order = ['admin', 'editor', 'moderator']
  const sorted = [...roles].sort((a, b) => (order.indexOf(a) + 1 || 99) - (order.indexOf(b) + 1 || 99))
  const shown = sorted.length > 1 ? sorted.filter(r => r !== 'reader') : sorted
  return shown.map(r => ROLE_LABEL[r] ?? r).join(', ')
}
