<script setup lang="ts">
/** Site footer: brand, useful links and the content notice. */
const { signedIn } = useSession()
const { parts } = useSiteParts()
const { choice, offered, asking } = useAdNetwork()
const app = !isApp() && offeredApp()
// only this browser knows it, not the server that may have drawn the page
const here = ref(false)
onMounted(() => (here.value = true))
const year = new Date().getFullYear()
</script>

<template>
  <footer class="footer">
    <div class="container grid">
      <div class="about">
        <UiLogo size="sm" />
        <p class="muted">
          Mangás, manhwas e manhuas para ler em qualquer tela.
        </p>
      </div>
      <nav
        aria-labelledby="rodape-explorar"
        class="links"
      >
        <h2 id="rodape-explorar">
          Explorar
        </h2>
        <NuxtLink to="/catalogo">Catálogo</NuxtLink>
        <NuxtLink to="/catalogo?ordem=LATEST_CHAPTER">Novos capítulos</NuxtLink>
        <NuxtLink to="/catalogo?ordem=POPULAR">Populares</NuxtLink>
        <NuxtLink to="/calendario">Calendário</NuxtLink>
        <NuxtLink to="/colecoes">Coleções</NuxtLink>
        <NuxtLink
          v-if="parts.groups || parts.groupRequests"
          to="/grupos"
        >Grupos de tradução</NuxtLink>
        <NuxtLink
          v-if="here && app"
          to="/aplicativo"
        >Aplicativo Android</NuxtLink>
      </nav>
      <nav
        aria-labelledby="rodape-conta"
        class="links"
      >
        <h2 id="rodape-conta">
          Sua conta
        </h2>
        <NuxtLink to="/biblioteca">Biblioteca</NuxtLink>
        <template v-if="parts.sales">
          <NuxtLink to="/assinatura">Assinatura</NuxtLink>
          <NuxtLink to="/moedas">Moedas</NuxtLink>
        </template>
        <template v-if="signedIn">
          <NuxtLink to="/perfil">Perfil</NuxtLink>
        </template>
        <template v-else>
          <NuxtLink to="/entrar">Entrar</NuxtLink>
          <NuxtLink to="/cadastro">Criar conta</NuxtLink>
        </template>
      </nav>
      <nav
        aria-labelledby="rodape-mangytoons"
        class="links"
      >
        <h2 id="rodape-mangytoons">
          Mangytoons
        </h2>
        <NuxtLink to="/sobre">Sobre</NuxtLink>
        <NuxtLink
          v-if="parts.donations"
          to="/apoiar"
        >Apoie o site</NuxtLink>
        <NuxtLink to="/termos">Termos de uso</NuxtLink>
        <NuxtLink to="/privacidade">Privacidade</NuxtLink>
        <NuxtLink to="/direitos-autorais">Direitos autorais</NuxtLink>
        <NuxtLink to="/termos#contato">Contato e denúncias</NuxtLink>
        <button
          v-if="here && (choice || offered)"
          type="button"
          class="btn btn-link"
          @click="asking = true"
        >
          Preferências de anúncios
        </button>
      </nav>
    </div>
    <div class="container notice">
      <p>© {{ year }} Mangytoons. Sua próxima história começa aqui.</p>
    </div>
  </footer>
</template>

<style scoped>
.footer {
  margin-top: var(--space-16);
  padding-top: var(--space-10);
  border-top: var(--border-width) solid var(--border);
  background: var(--surface);
}

.grid {
  display: grid;
  grid-template-columns: 2fr repeat(3, 1fr);
  gap: var(--space-8);
}

.about p {
  max-width: 28ch;
  margin: var(--space-3) 0 0;
  font-size: var(--text-sm);
}

.links {
  display: grid;
  align-content: start;
  gap: var(--space-2);
}

.links h2 {
  margin: 0 0 var(--space-1);
  font-family: var(--font-sans);
  font-size: var(--text-xs);
  font-weight: var(--weight-semibold);
  letter-spacing: var(--tracking-wide);
  text-transform: uppercase;
  color: var(--muted);
}

.links a {
  width: fit-content;
  color: var(--fg);
  font-size: var(--text-sm);
  text-decoration: none;
}

.links a:hover {
  color: var(--accent-text);
  text-decoration: underline;
}

.notice {
  margin-top: var(--space-10);
  padding-block: var(--space-6);
  border-top: var(--border-width) solid var(--border);
  color: var(--muted);
  font-size: var(--text-xs);
}

.notice p {
  margin: 0;
}

@media (width < 768px) {
  .grid {
    grid-template-columns: 1fr 1fr;
  }

  .about {
    grid-column: 1 / -1;
  }
}
</style>
