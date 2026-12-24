<script setup lang="ts">
import { initials } from '~/utils/account'
import { BadgeCheck, Coins, BookMarked, Download, Heart, LogOut, Monitor, Moon, Palette, Search, Sun, User } from 'lucide-vue-next'

/**
 * Site header.
 * - wide (≥ 1024px): logo, main navigation, search field with suggestions,
 *   theme/user menu, sign-in and sign-up;
 * - tablet (768–1023px): the search field becomes a button (dialog) and
 *   sign-up stays in the footer and on the sign-in page;
 * - mobile (< 768px): one compact row (logo, search, account); navigation
 *   moves to <AppBottomNav>.
 */
const { user, signedIn, logout } = useSession()
const { preference, preferences, set: setTheme } = useTheme()
const { parts } = useSiteParts()
const route = useRoute()
const router = useRouter()
const searchOpen = ref(false)

const THEME_ICON = { dark: Moon, light: Sun, sepia: Palette, system: Monitor } as const

const themeItems = computed<UiMenuEntry[]>(() =>
  preferences.map((p, i) => ({
    label: THEME_LABEL[p],
    icon: THEME_ICON[p],
    checked: preference.value === p,
    heading: i === 0 ? 'Tema' : undefined,
    onSelect: () => setTheme(p),
  })),
)

const userItems = computed<UiMenuEntry[]>(() => [
  { label: 'Perfil', icon: User, to: '/perfil' },
  { label: 'Biblioteca', icon: BookMarked, to: '/biblioteca' },
  { label: 'Downloads', icon: Download, to: '/downloads' },
  ...(parts.value.sales
    ? [{ label: 'Assinatura', icon: BadgeCheck, to: '/assinatura' }, { label: 'Minhas moedas', icon: Coins, to: '/moedas' }]
    : []),
  ...(parts.value.donations ? [{ label: 'Apoiar o site', icon: Heart, to: '/apoiar' }] : []),
  ...themeItems.value.map((t, i) => ({ ...t, separated: i === 0 })),
  { label: 'Sair', icon: LogOut, danger: true, separated: true, onSelect: signOut },
])

const userInitials = computed(() => initials(user.value?.displayName))

const signInLink = computed(() => ({ path: '/entrar', query: route.path !== '/' && route.path !== '/entrar' ? { next: route.fullPath } : {} }))

async function signOut() {
  await logout()
  router.push('/')
}
</script>

<template>
  <header class="header">
    <div class="container bar">
      <NuxtLink
        to="/"
        class="brand"
        aria-label="Mangytoons — início"
      >
        <UiLogo />
      </NuxtLink>

      <nav
        aria-label="Principal"
        class="nav desktop-only"
      >
        <NuxtLink
          to="/"
          class="start"
        >Início</NuxtLink>
        <NuxtLink to="/catalogo">Catálogo</NuxtLink>
        <NuxtLink to="/calendario">Calendário</NuxtLink>
        <NuxtLink to="/colecoes">Coleções</NuxtLink>
        <NuxtLink to="/biblioteca">Biblioteca</NuxtLink>
      </nav>

      <div class="search wide-only">
        <SearchBox id="busca" />
      </div>

      <div class="actions">
        <button
          type="button"
          class="btn btn-ghost btn-icon narrow-only"
          aria-label="Buscar obras"
          @click="searchOpen = true"
        >
          <Search
            :size="20"
            aria-hidden="true"
          />
        </button>

        <NotificationBell v-if="signedIn" />

        <UiMenu
          v-if="signedIn"
          :items="userItems"
          :title="user?.displayName"
        >
          <template #trigger>
            <!-- the name is the visible text (screen-reader only on narrow
                 screens); the initials are drawn by CSS, outside the name -->
            <button
              type="button"
              class="account"
            >
              <span
                class="avatar"
                :data-initials="userInitials"
                aria-hidden="true"
              />
              <span class="sr-only">Conta de </span>
              <span class="account-name">{{ user?.displayName }}</span>
            </button>
          </template>
        </UiMenu>

        <template v-else>
          <UiMenu :items="themeItems">
            <template #trigger>
              <button
                type="button"
                class="btn btn-ghost btn-icon"
                aria-label="Tema"
              >
                <component
                  :is="THEME_ICON[preference]"
                  :size="20"
                  aria-hidden="true"
                />
              </button>
            </template>
          </UiMenu>
          <UiButton
            :to="signInLink"
            size="sm"
            variant="ghost"
            class="sign-in"
          >
            Entrar
          </UiButton>
          <UiButton
            to="/cadastro"
            size="sm"
            variant="primary"
            class="wide-only"
          >
            Criar conta
          </UiButton>
        </template>
      </div>
    </div>

    <UiDialog
      v-model:open="searchOpen"
      title="Buscar"
      placement="top"
    >
      <SearchBox
        id="busca-movel"
        autofocus
        inline
        @navigate="searchOpen = false"
      />
    </UiDialog>
  </header>
</template>

<style scoped>
.header {
  position: sticky;
  top: 0;
  height: var(--header-h);
  padding-top: env(safe-area-inset-top, 0px);
  z-index: var(--z-header);
  border-bottom: var(--border-width) solid var(--border);
  background: color-mix(in srgb, var(--bg) 88%, transparent);
  backdrop-filter: saturate(1.4) blur(12px);
}

.bar {
  display: flex;
  align-items: center;
  gap: var(--space-6);
  height: 100%;
}

.brand {
  display: inline-flex;
  flex: none;
  border-radius: var(--radius-md);
  text-decoration: none;
}

.nav {
  display: flex;
  gap: var(--space-1);
}

.nav a {
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-full);
  color: var(--muted);
  font-weight: var(--weight-semibold);
  text-decoration: none;
  transition: color var(--duration-fast) var(--ease-out), background-color var(--duration-fast) var(--ease-out);
}

.nav a:hover {
  color: var(--fg);
  background: var(--surface-2);
}

.nav a[aria-current='page'] {
  color: var(--fg);
  background: var(--surface-2);
}

.search {
  flex: 1;
  max-width: 28rem;
  margin-left: auto;
}

.actions {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  margin-left: auto;
}

.search + .actions {
  margin-left: 0;
}

.account {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-1);
  border: 0;
  border-radius: var(--radius-full);
  background: transparent;
  color: var(--fg);
  font-weight: var(--weight-semibold);
  cursor: pointer;
}

.account:hover {
  background: var(--surface-2);
}

.account-name {
  max-width: 10rem;
  padding-right: var(--space-2);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.avatar::before {
  content: attr(data-initials);
}

.avatar {
  display: grid;
  place-items: center;
  width: var(--control-h-sm);
  height: var(--control-h-sm);
  border-radius: var(--radius-full);
  background: var(--accent);
  color: var(--accent-fg);
  font-size: var(--text-xs);
  font-weight: var(--weight-bold);
}

.narrow-only {
  display: none;
}

@media (width < 1200px) {
  .wide-only {
    display: none;
  }

  .narrow-only {
    display: inline-flex;
  }

  /* only the avatar shows; the name stays for screen readers */
  .account-name {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  /* the hidden search field no longer pushes the actions to the right */
  .search + .actions {
    margin-left: auto;
  }
}

@media (width < 1024px) {
  .bar {
    gap: var(--space-3);
  }

  .nav {
    gap: 0;
  }

  .nav a {
    padding-inline: var(--space-2);
  }

  /* the logo goes there too */
  .nav .start {
    display: none;
  }
}

@media (width < 768px) {
  .bar {
    gap: var(--space-2);
  }

  .desktop-only {
    display: none;
  }
}

/* very narrow screens (or 400% zoom): "Entrar" stays in the bottom bar */
@media (width < 360px) {
  .sign-in {
    display: none;
  }
}

@media (width < 360px) {
  .brand :deep(.ui-logo) {
    --logo-size: 1.625rem;
  }

  .actions {
    gap: var(--space-1);
  }
}
</style>
