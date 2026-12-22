<template>
  <div class="app">
    <a
      href="#conteudo"
      class="skip-link"
    >Pular para o conteúdo</a>
    <AppHeader />
    <AnnouncementBar />
    <main
      id="conteudo"
      class="container main"
      tabindex="-1"
    >
      <slot />
    </main>
    <AppFooter />
    <AppBottomNav />
    <UiToastHost />
  </div>
</template>

<style scoped>
.app {
  display: flex;
  flex-direction: column;
  min-height: 100vh;
}

.main {
  flex: 1;
  /* the footer starts below the fold, so loading content doesn't push it
     around the screen (layout shift) */
  min-height: calc(100vh - var(--header-h));
  padding-top: var(--space-6);
}

.main:focus {
  outline: none;
}

@media (width < 768px) {
  /* room for the fixed bottom navigation */
  .app {
    padding-bottom: calc(var(--bottom-nav-h) + env(safe-area-inset-bottom));
  }
}
</style>
