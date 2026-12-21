<script setup lang="ts">
const { user, permissions, logout } = useSession()
const nav = computed(() => allowedNav(permissions.value))
const open = ref(false)
const route = useRoute()
watch(() => route.fullPath, () => {
  open.value = false
})

async function signOut() {
  await logout()
  await navigateTo('/entrar')
}
</script>

<template>
  <div class="shell">
    <aside
      class="sidebar"
      :class="{ open }"
    >
      <div class="brand">
        Mangytoons <span>admin</span>
      </div>
      <nav aria-label="Seções do painel">
        <NuxtLink
          v-for="item in nav"
          :key="item.to"
          :to="item.to"
          :class="{ active: item.to === '/' ? route.path === '/' : route.path.startsWith(item.to) }"
        >
          {{ item.label }}
        </NuxtLink>
      </nav>
    </aside>
    <div class="main">
      <header class="topbar">
        <button
          class="btn btn-sm menu-btn"
          :aria-expanded="open"
          aria-label="Menu"
          @click="open = !open"
        >
          ☰
        </button>
        <span class="who">{{ user?.displayName }} <span class="muted">({{ user?.roles.join(', ') }})</span></span>
        <button
          class="btn btn-sm"
          @click="signOut"
        >
          Sair
        </button>
      </header>
      <main
        id="conteudo"
        class="content"
      >
        <slot />
      </main>
    </div>
    <ConfirmDialog />
    <ToastHost />
  </div>
</template>

<style scoped>
.shell {
  display: grid;
  grid-template-columns: 240px 1fr;
  min-height: 100vh;
}

.sidebar {
  background: var(--sidebar);
  color: var(--sidebar-fg);
  padding: 1rem 0.75rem;
}

.brand {
  font-weight: 800;
  font-size: 1.1rem;
  padding: 0.25rem 0.5rem 1rem;
}

.brand span {
  font-weight: 500;
  opacity: 0.7;
}

nav {
  display: grid;
  gap: 0.15rem;
}

nav a {
  color: inherit;
  text-decoration: none;
  padding: 0.5rem 0.75rem;
  border-radius: var(--radius-md);
}

nav a:hover {
  background: var(--sidebar-hover);
}

nav a.active {
  background: var(--sidebar-active);
  color: var(--sidebar-active-fg);
  font-weight: 600;
}

.main {
  min-width: 0;
}

.topbar {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 0.75rem;
  padding: 0.6rem 1.5rem;
  background: var(--surface);
  border-bottom: 1px solid var(--border);
}

.who {
  margin-right: auto;
}

.menu-btn {
  display: none;
}

.content {
  padding: 1.5rem;
  max-width: 1300px;
}

@media (max-width: 860px) {
  .shell {
    grid-template-columns: 1fr;
  }

  .sidebar {
    display: none;
  }

  .sidebar.open {
    display: block;
  }

  .menu-btn {
    display: inline-flex;
  }

  .content {
    padding: 1rem;
  }
}
</style>
