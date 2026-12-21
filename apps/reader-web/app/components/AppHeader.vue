<script setup lang="ts">
const { user, signedIn, logout } = useSession()
const { theme, themes, set } = useTheme()
const route = useRoute()
const router = useRouter()
const search = ref(typeof route.query.q === 'string' ? route.query.q : '')
const menuOpen = ref(false)

const THEME_LABEL = { light: 'Claro', dark: 'Escuro', sepia: 'Sépia' } as const

function submit() {
  router.push({ path: '/catalogo', query: search.value.trim() ? { q: search.value.trim() } : {} })
}

async function signOut() {
  menuOpen.value = false
  await logout()
  router.push('/')
}

watch(() => route.fullPath, () => {
  menuOpen.value = false
})
</script>

<template>
  <header class="header">
    <div class="container bar">
      <NuxtLink
        to="/"
        class="brand"
      >Mangytoons</NuxtLink>
      <nav
        aria-label="Principal"
        class="nav"
      >
        <NuxtLink to="/catalogo">Catálogo</NuxtLink>
        <NuxtLink
          v-if="signedIn"
          to="/biblioteca"
        >Biblioteca</NuxtLink>
      </nav>
      <form
        role="search"
        class="search"
        @submit.prevent="submit"
      >
        <label
          for="busca"
          class="sr-only"
        >Buscar obras</label>
        <input
          id="busca"
          v-model="search"
          class="input"
          type="search"
          placeholder="Buscar obras…"
          maxlength="200"
        >
      </form>
      <label
        class="sr-only"
        for="tema"
      >Tema</label>
      <select
        id="tema"
        class="input theme"
        :value="theme"
        @change="set(($event.target as HTMLSelectElement).value as 'light' | 'dark' | 'sepia')"
      >
        <option
          v-for="t in themes"
          :key="t"
          :value="t"
        >
          {{ THEME_LABEL[t] }}
        </option>
      </select>
      <div
        v-if="signedIn"
        class="user"
      >
        <button
          class="btn btn-ghost"
          :aria-expanded="menuOpen"
          aria-controls="menu-usuario"
          @click="menuOpen = !menuOpen"
        >
          {{ user?.displayName }}
        </button>
        <ul
          v-show="menuOpen"
          id="menu-usuario"
          class="menu card"
        >
          <li><NuxtLink to="/perfil">Perfil</NuxtLink></li>
          <li><NuxtLink to="/biblioteca">Biblioteca</NuxtLink></li>
          <li>
            <button
              class="linklike"
              @click="signOut"
            >
              Sair
            </button>
          </li>
        </ul>
      </div>
      <div
        v-else
        class="row"
      >
        <NuxtLink
          class="btn btn-sm"
          :to="{ path: '/entrar', query: route.path !== '/' ? { next: route.fullPath } : {} }"
        >Entrar</NuxtLink>
        <NuxtLink
          class="btn btn-sm btn-primary"
          to="/cadastro"
        >Criar conta</NuxtLink>
      </div>
    </div>
  </header>
</template>

<style scoped>
.header {
  position: sticky;
  top: 0;
  z-index: var(--z-header);
  background: var(--surface);
  border-bottom: 1px solid var(--border);
}

.bar {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  min-height: 3.75rem;
  flex-wrap: wrap;
  padding-block: 0.4rem;
}

.brand {
  font-weight: 800;
  font-size: 1.2rem;
  color: var(--accent);
  text-decoration: none;
}

.nav {
  display: flex;
  gap: 0.9rem;
}

.nav a {
  text-decoration: none;
  font-weight: 600;
}

.nav a.router-link-active {
  color: var(--accent);
}

.search {
  flex: 1 1 12rem;
}

.theme {
  width: auto;
}

.user {
  position: relative;
}

.menu {
  position: absolute;
  right: 0;
  top: calc(100% + 0.3rem);
  min-width: 10rem;
  list-style: none;
  margin: 0;
  padding: 0.5rem;
  display: grid;
  gap: 0.2rem;
}

.menu a,
.linklike {
  display: block;
  width: 100%;
  padding: 0.4rem 0.6rem;
  border-radius: var(--radius-sm);
  text-decoration: none;
  background: none;
  border: 0;
  font: inherit;
  color: inherit;
  text-align: left;
  cursor: pointer;
}

.menu a:hover,
.linklike:hover {
  background: var(--surface-2);
}
</style>
