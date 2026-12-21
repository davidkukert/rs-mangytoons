<template>
  <div>
    <a
      href="#conteudo"
      class="skip-link"
    >Pular para o conteúdo</a>
    <AppHeader />
    <main
      id="conteudo"
      class="container"
      tabindex="-1"
    >
      <slot />
    </main>
    <footer class="container footer muted">
      <p>Mangytoons — conteúdo próprio, licenciado ou autorizado.</p>
    </footer>
  </div>
</template>

<style scoped>
.footer {
  padding-block: 2rem;
  font-size: 0.85rem;
  border-top: 1px solid var(--border);
  margin-top: 3rem;
}
</style>
