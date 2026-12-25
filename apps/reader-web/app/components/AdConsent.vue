<script setup lang="ts">
/** Asks before anything of the ad network loads. Both answers weigh the same. */
const { choice, network, offered, asking, choose } = useAdNetwork()
const show = computed(() => asking.value || (!!offered.value && !choice.value))
const box = ref<HTMLElement | null>(null)
// asked for by the person: the keyboard goes there
watch(asking, async (a) => {
  if (!a) return
  await nextTick()
  box.value?.focus()
})
</script>

<template>
  <section
    v-if="show"
    ref="box"
    class="consent"
    aria-labelledby="h-anuncios-rede"
    tabindex="-1"
  >
    <div>
      <h2 id="h-anuncios-rede">
        {{ network === 'adsterra' ? 'Anúncios da Adsterra' : 'Anúncios do Google' }}
      </h2>
      <p v-if="network === 'adsterra'">
        Eles ajudam a manter o site. <strong>Aceite só se você tiver 18 anos ou mais.</strong> Se aceitar, a Adsterra e os anunciantes recebem dados como seu IP e podem usar cookies, inclusive para escolher os anúncios. Se recusar, tudo funciona igual. <NuxtLink to="/privacidade#anuncios">Saiba mais</NuxtLink>
      </p>
      <p v-else>
        Eles ajudam a manter o site. Se você aceitar, o Google recebe dados como seu IP e usa cookies para limitar repetições e contar resultados. Os anúncios não são personalizados. Se recusar, o site funciona igual. <NuxtLink to="/privacidade#anuncios">Saiba mais</NuxtLink>
      </p>
    </div>
    <div class="actions">
      <UiButton @click="choose('no')">
        Recusar
      </UiButton>
      <UiButton @click="choose('yes')">
        {{ network === 'adsterra' ? 'Tenho 18 anos e aceito' : 'Aceitar' }}
      </UiButton>
    </div>
  </section>
</template>

<style scoped>
.consent {
  position: fixed;
  inset: auto var(--space-4) var(--space-4);
  z-index: var(--z-header);
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3) var(--space-6);
  align-items: center;
  max-width: 60rem;
  max-height: 60dvh;
  margin-inline: auto;
  overflow-y: auto;
  padding: var(--space-4);
  border: var(--border-width) solid var(--border-strong);
  border-radius: var(--radius-lg);
  background: var(--surface);
  box-shadow: var(--shadow-lg);
}

.consent > :first-child {
  flex: 1 1 18rem;
}

h2 {
  margin: 0;
  font-size: var(--text-base);
}

p {
  margin: var(--space-1) 0 0;
  font-size: var(--text-sm);
}

.actions {
  display: flex;
  flex: 1 1 auto;
  gap: var(--space-2);
}

.actions > * {
  flex: 1;
}

@media (width < 768px) {
  /* above the bottom navigation */
  .consent {
    bottom: calc(var(--bottom-nav-h) + env(safe-area-inset-bottom) + var(--space-2));
    inset-inline: var(--space-2);
  }
}
</style>
