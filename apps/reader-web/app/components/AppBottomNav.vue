<script setup lang="ts">
import { BookMarked, Compass, House, LibraryBig, LogIn, User } from 'lucide-vue-next'

/** Main navigation on small screens (fixed to the bottom, thumb-friendly). */
const { signedIn } = useSession()
const route = useRoute()

const items = computed(() => [
  { to: '/', label: 'Início', icon: House, active: route.path === '/' },
  { to: '/catalogo', label: 'Catálogo', icon: Compass, active: route.path.startsWith('/catalogo') || route.path.startsWith('/obras') },
  { to: '/colecoes', label: 'Coleções', icon: LibraryBig, active: route.path.startsWith('/colecoes') || route.path.startsWith('/listas') },
  { to: '/biblioteca', label: 'Biblioteca', icon: BookMarked, active: route.path.startsWith('/biblioteca') },
  signedIn.value
    ? { to: '/perfil', label: 'Perfil', icon: User, active: route.path.startsWith('/perfil') }
    : { to: '/entrar', label: 'Entrar', icon: LogIn, active: route.path === '/entrar' || route.path === '/cadastro' },
])
</script>

<template>
  <nav
    class="bottom-nav"
    aria-label="Principal"
  >
    <NuxtLink
      v-for="item in items"
      :key="item.to"
      :to="item.to"
      class="item"
      :class="{ active: item.active }"
      :aria-current="item.active ? 'page' : undefined"
    >
      <component
        :is="item.icon"
        :size="22"
        aria-hidden="true"
      />
      <span>{{ item.label }}</span>
    </NuxtLink>
  </nav>
</template>

<style scoped>
.bottom-nav {
  position: fixed;
  left: 0;
  right: 0;
  bottom: 0;
  z-index: var(--z-header);
  display: none;
  grid-template-columns: repeat(5, 1fr);
  height: calc(var(--bottom-nav-h) + env(safe-area-inset-bottom));
  padding-bottom: env(safe-area-inset-bottom);
  border-top: var(--border-width) solid var(--border);
  background: color-mix(in srgb, var(--bg) 92%, transparent);
  backdrop-filter: saturate(1.4) blur(12px);
}

.item {
  display: grid;
  place-content: center;
  justify-items: center;
  gap: var(--space-0-5);
  color: var(--muted);
  font-size: var(--text-2xs);
  font-weight: var(--weight-semibold);
  text-decoration: none;
}

.item.active {
  color: var(--accent-text);
}

.item:focus-visible {
  outline-offset: -3px;
}

@media (width < 768px) {
  .bottom-nav {
    display: grid;
  }
}
</style>
