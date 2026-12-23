<script setup lang="ts">
import { ChevronRight, LogOut, Menu, Monitor, Moon, PanelLeftClose, PanelLeftOpen, Search, Sun, UserRound } from 'lucide-vue-next'
import { navSections, roleSummary, sectionFor } from '~/utils/navigation'

const { user, permissions, logout } = useSession()
const { theme, set: setTheme } = useAdminTheme()
const route = useRoute()
const sections = computed(() => navSections(permissions.value))

// ----- sidebar: collapsible on wide screens, a drawer on narrow ones -------------------
const COLLAPSE_KEY = 'mt.admin.sidebar'
const collapsed = ref(localStorage.getItem(COLLAPSE_KEY) === 'collapsed')
watch(collapsed, (c) => {
  if (c) localStorage.setItem(COLLAPSE_KEY, 'collapsed')
  else localStorage.removeItem(COLLAPSE_KEY)
})
const drawer = ref(false)
watch(() => route.fullPath, () => {
  drawer.value = false
})
function isActive(to: string) {
  return to === '/' ? route.path === '/' : route.path === to || route.path.startsWith(`${to}/`)
}

// ----- what waits for someone -----------------------------------------------------------
const pending = usePendingCounts()
watch(() => route.fullPath, () => void pending.refresh(), { immediate: true })
function onVisible() {
  if (document.visibilityState === 'visible') void pending.refresh()
}
onMounted(() => document.addEventListener('visibilitychange', onVisible))
onBeforeUnmount(() => document.removeEventListener('visibilitychange', onVisible))

// ----- breadcrumbs -------------------------------------------------------------------
const trailState = useTrailState()
const trail = computed(() => {
  const section = sectionFor(route.path)
  const extra = trailState.value.path === route.path ? trailState.value.steps : []
  const steps = [...(section ? [{ label: section.label, to: section.to as string | undefined }] : []), ...extra]
  // the last step is the current page (no link)
  return steps.map((s, i) => (i === steps.length - 1 ? { label: s.label } : s))
})

// ----- quick search (Ctrl+K / ⌘K) ------------------------------------------------------
const palette = ref(false)
const isMac = /Mac|iPhone|iPad/.test(navigator.platform)
function onKey(e: KeyboardEvent) {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
    e.preventDefault()
    palette.value = !palette.value
  }
}
onMounted(() => window.addEventListener('keydown', onKey))
onBeforeUnmount(() => window.removeEventListener('keydown', onKey))

// ----- theme and account ---------------------------------------------------------------
const THEME_ICON = { system: Monitor, light: Sun, dark: Moon }
const themeItems = computed<UiMenuEntry[]>(() => ADMIN_THEMES.map(t => ({
  label: t.label,
  icon: THEME_ICON[t.value],
  checked: theme.value === t.value,
  onSelect: () => setTheme(t.value),
})))
const role = computed(() => roleSummary(user.value?.roles ?? []))
const accountItems = computed<UiMenuEntry[]>(() => [
  { label: 'Minha conta', icon: UserRound, onSelect: () => void navigateTo('/minha-conta') },
  { label: 'Sair', icon: LogOut, danger: true, onSelect: signOut },
])
const initials = computed(() => {
  const words = (user.value?.displayName ?? '').trim().split(/\s+/).filter(Boolean)
  return ((words[0]?.[0] ?? '') + (words.length > 1 ? words.at(-1)![0] : '')).toUpperCase() || '?'
})

async function signOut() {
  await logout()
  await navigateTo('/entrar')
}
</script>

<template>
  <div
    class="shell"
    :class="{ collapsed }"
  >
    <a
      href="#conteudo"
      class="skip-link"
    >Pular para o conteúdo</a>

    <aside class="sidebar wide">
      <div class="brand">
        <NuxtLink
          to="/"
          class="brand-link"
          aria-label="Mangytoons admin — painel"
        >
          <UiLogo
            :mark-only="collapsed"
            size="sm"
            suffix="admin"
          />
        </NuxtLink>
      </div>
      <AdminNav
        :sections="sections"
        :collapsed="collapsed"
        :is-active="isActive"
        :counts="pending.counts.value"
      />
      <button
        type="button"
        class="collapse"
        :aria-pressed="collapsed"
        :aria-label="collapsed ? 'Expandir menu lateral' : 'Recolher menu lateral'"
        :title="collapsed ? 'Expandir menu lateral' : 'Recolher menu lateral'"
        @click="collapsed = !collapsed"
      >
        <component
          :is="collapsed ? PanelLeftOpen : PanelLeftClose"
          :size="18"
          aria-hidden="true"
        />
        <span v-if="!collapsed">Recolher</span>
      </button>
    </aside>

    <UiDrawer
      v-model:open="drawer"
      side="left"
      title="Menu"
      class="nav-drawer"
    >
      <AdminNav
        :sections="sections"
        :collapsed="false"
        :is-active="isActive"
        :counts="pending.counts.value"
      />
    </UiDrawer>

    <div class="main">
      <header class="topbar">
        <button
          type="button"
          class="btn btn-ghost btn-sm btn-icon narrow"
          aria-label="Abrir menu"
          :aria-expanded="drawer"
          @click="drawer = true"
        >
          <Menu
            :size="20"
            aria-hidden="true"
          />
        </button>

        <nav
          aria-label="Trilha"
          class="crumbs"
        >
          <ol>
            <li
              v-for="(s, i) in trail"
              :key="i"
            >
              <ChevronRight
                v-if="i > 0"
                class="sep"
                :size="14"
                aria-hidden="true"
              />
              <NuxtLink
                v-if="s.to"
                :to="s.to"
              >
                {{ s.label }}
              </NuxtLink>
              <span
                v-else
                aria-current="page"
              >{{ s.label }}</span>
            </li>
          </ol>
        </nav>

        <button
          type="button"
          class="quick"
          :aria-keyshortcuts="isMac ? 'Meta+K' : 'Control+K'"
          @click="palette = true"
        >
          <Search
            :size="16"
            aria-hidden="true"
          />
          <span class="quick-label">Pesquisar</span>
          <kbd aria-hidden="true">{{ isMac ? '⌘' : 'Ctrl' }} K</kbd>
        </button>

        <UiMenu
          :items="themeItems"
          align="end"
        >
          <template #trigger>
            <button
              type="button"
              class="btn btn-ghost btn-sm btn-icon"
              aria-label="Tema"
            >
              <component
                :is="THEME_ICON[theme]"
                :size="18"
                aria-hidden="true"
              />
            </button>
          </template>
        </UiMenu>

        <UiMenu
          :items="accountItems"
          align="end"
        >
          <template #trigger>
            <button
              type="button"
              class="account"
            >
              <span
                class="avatar"
                :data-initials="initials"
                aria-hidden="true"
              />
              <span class="sr-only">Conta de </span>
              <span class="who">
                <span class="name">{{ user?.displayName }}</span>
                <span class="role">{{ role }}</span>
              </span>
            </button>
          </template>
        </UiMenu>
      </header>

      <main
        id="conteudo"
        class="content"
        tabindex="-1"
      >
        <slot />
      </main>
    </div>

    <CommandPalette v-model:open="palette" />
    <ConfirmDialog />
    <ToastHost />
  </div>
</template>

<style scoped>
.shell {
  --sidebar-w: 15.5rem;
  --admin-topbar-h: 3.5rem;

  display: grid;
  grid-template-columns: var(--sidebar-w) minmax(0, 1fr);
  min-height: 100vh;

  /* the sidebar color runs the whole page height (the sidebar itself is sticky) */
  background: linear-gradient(to right, var(--sidebar) var(--sidebar-w), var(--bg) var(--sidebar-w));
}

.shell.collapsed {
  --sidebar-w: 4rem;
}

/* ----- sidebar ----- */
.sidebar {
  position: sticky;
  top: 0;
  display: flex;
  flex-direction: column;
  height: 100vh;
  padding: var(--space-3) var(--space-2);
  overflow-y: auto;
  background: var(--sidebar);
  color: var(--sidebar-fg);
}

.brand {
  display: flex;
  align-items: center;
  min-height: calc(var(--admin-topbar-h) - var(--space-3));
  padding: 0 var(--space-2) var(--space-3);
}

.brand-link {
  color: inherit;
  text-decoration: none;
}

.brand :deep(.ui-logo) {
  color: var(--sidebar-fg);
}

.brand :deep(.ui-logo-suffix) {
  color: inherit;
  font-weight: var(--weight-regular);
}

.collapse {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  margin-top: auto;
  padding: var(--space-2) var(--space-3);
  border: 0;
  border-radius: var(--radius-md);
  background: none;
  color: inherit;
  font: inherit;
  font-size: var(--text-sm);
  opacity: 0.8;
  cursor: pointer;
}

.collapsed .collapse {
  justify-content: center;
  padding-inline: 0;
}

.collapse:hover {
  background: var(--sidebar-hover);
  opacity: 1;
}

/* ----- top bar ----- */
.main {
  min-width: 0;
}

.topbar {
  position: sticky;
  top: 0;
  z-index: var(--z-header);
  display: flex;
  align-items: center;
  gap: var(--space-2);
  height: var(--admin-topbar-h);
  padding: 0 var(--space-5);
  border-bottom: var(--border-width) solid var(--border);
  background: color-mix(in srgb, var(--surface) 92%, transparent);
  backdrop-filter: blur(8px);
}

.crumbs {
  flex: 1;
  min-width: 0;
}

.crumbs ol {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  margin: 0;
  padding: 0;
  list-style: none;
  font-size: var(--text-sm);
  white-space: nowrap;
}

.crumbs li {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  min-width: 0;
}

.crumbs li:last-child {
  overflow: hidden;
}

.crumbs a {
  color: var(--muted);
  text-decoration: none;
}

.crumbs [aria-current] {
  overflow: hidden;
  font-weight: var(--weight-semibold);
  text-overflow: ellipsis;
}

.sep {
  flex: none;
  color: var(--subtle);
}

.crumbs a:hover {
  color: var(--fg);
  text-decoration: underline;
}

.quick {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  width: min(16rem, 30vw);
  height: var(--control-h-sm);
  padding: 0 var(--space-2) 0 var(--space-3);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-md);
  background: var(--surface-2);
  color: var(--muted);
  font: inherit;
  font-size: var(--text-sm);
  cursor: pointer;
}

.quick-label {
  flex: 1;
  text-align: left;
}

.quick kbd {
  padding: 0 var(--space-1);
  border: var(--border-width) solid var(--border-strong);
  border-radius: var(--radius-xs);
  font-family: var(--font-mono);
  font-size: var(--text-xs);
}

.quick:hover {
  border-color: var(--border-strong);
  color: var(--fg);
}

.account {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-1) var(--space-2) var(--space-1) var(--space-1);
  border: 0;
  border-radius: var(--radius-full);
  background: none;
  color: inherit;
  font: inherit;
  text-align: left;
  cursor: pointer;
}

.account:hover {
  background: var(--surface-2);
}

.avatar {
  display: grid;
  place-items: center;
  flex: none;
  width: var(--control-h-sm);
  height: var(--control-h-sm);
  border-radius: var(--radius-full);
  background: var(--accent);
  color: var(--accent-fg);
  font-size: var(--text-xs);
  font-weight: var(--weight-bold);
}

.avatar::before {
  content: attr(data-initials);
}

.who {
  display: grid;
  line-height: var(--leading-tight);
}

.name {
  font-size: var(--text-sm);
  font-weight: var(--weight-semibold);
}

.role {
  color: var(--muted);
  font-size: var(--text-xs);
}

.content {
  --ui-dt-sticky-top: var(--admin-topbar-h);

  max-width: 82rem;
  padding: var(--space-6);
}

.content:focus {
  outline: none;
}

.narrow {
  display: none;
}

@media (width < 960px) {
  .shell,
  .shell.collapsed {
    grid-template-columns: minmax(0, 1fr);
    background: var(--bg);
  }

  .wide {
    display: none;
  }

  .narrow {
    display: inline-flex;
  }

  .topbar {
    padding: 0 var(--space-3);
  }

  .content {
    padding: var(--space-4);
  }
}

@media (width < 640px) {
  .quick {
    width: auto;
  }

  .quick kbd,
  .crumbs li:not(:last-child),
  .crumbs li:last-child .sep {
    display: none;
  }

  /* the labels stay for screen readers */
  .quick-label,
  .who {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
}
</style>
