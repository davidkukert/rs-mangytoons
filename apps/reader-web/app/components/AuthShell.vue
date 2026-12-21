<script setup lang="ts">
/**
 * Split layout of the account screens: brand art on one side, the form on the
 * other. Below 768px the art becomes a slim band above the form.
 */
defineProps<{ title: string, subtitle?: string }>()
</script>

<template>
  <div class="auth-shell">
    <aside
      class="art"
      aria-hidden="true"
    >
      <div class="panels">
        <span class="p1" />
        <span class="p2" />
        <span class="p3" />
        <span class="p4" />
        <span class="p5" />
      </div>
      <div class="brand">
        <UiLogo
          class="logo"
          size="lg"
        />
        <p class="tagline">
          Mangás, manhwas e manhuas para ler onde você estiver, continuando
          exatamente de onde parou.
        </p>
      </div>
    </aside>
    <section
      class="form-side"
      aria-labelledby="auth-title"
    >
      <h1 id="auth-title">
        {{ title }}
      </h1>
      <p
        v-if="subtitle"
        class="subtitle"
      >
        {{ subtitle }}
      </p>
      <slot />
      <div
        v-if="$slots.footer"
        class="footer"
      >
        <slot name="footer" />
      </div>
    </section>
  </div>
</template>

<style scoped>
.auth-shell {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  width: min(960px, 100%);
  min-height: 560px;
  margin: var(--space-4) auto var(--space-12);
  overflow: hidden;
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-xl);
  background: var(--surface);
  box-shadow: var(--shadow-lg);
}

/* --- brand art: comic panels in the accent tones --------------------------------- */
.art {
  position: relative;
  display: flex;
  flex-direction: column;
  justify-content: flex-end;
  padding: var(--space-8);
  overflow: hidden;
  /* text sits on the plain accent (the same pair as primary buttons) */
  background:
    radial-gradient(circle at 75% 10%, color-mix(in srgb, var(--accent-fg) 18%, transparent), transparent 45%),
    var(--accent);
  color: var(--accent-fg);
}

.panels {
  position: absolute;
  inset: var(--space-6) var(--space-6) auto;
  height: min(55%, 18rem);
  display: grid;
  grid-template: 1fr 1fr / 1.2fr 1fr 0.8fr;
  gap: var(--space-2);
  transform: rotate(-4deg);
  opacity: 0.55;
}

.panels span {
  border: 3px solid color-mix(in srgb, var(--accent-fg) 85%, transparent);
  border-radius: var(--radius-xs);
  background: color-mix(in srgb, var(--accent-fg) 10%, transparent);
}

.p1 {
  grid-row: span 2;
}

.p4 {
  grid-column: span 2;
}

.p5 {
  display: none;
}

.brand {
  position: relative;
  display: grid;
  gap: var(--space-3);
}

.logo {
  color: var(--accent-fg);
}

.logo :deep(.bubble) {
  fill: var(--accent-fg);
}

.logo :deep(.letter) {
  stroke: var(--accent);
}

.tagline {
  max-width: 28ch;
  margin: 0;
  font-size: var(--text-lg);
  line-height: var(--leading-snug);
}

/* --- form ------------------------------------------------------------------------------ */
.form-side {
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: var(--space-4);
  padding: var(--space-10) var(--space-8);
}

.form-side h1 {
  margin: 0;
  font-size: var(--text-3xl);
}

.subtitle {
  margin: calc(var(--space-2) * -1) 0 0;
  color: var(--muted);
}

.footer {
  padding-top: var(--space-4);
  border-top: var(--border-width) solid var(--border);
  color: var(--muted);
  font-size: var(--text-sm);
}

@media (width < 768px) {
  .auth-shell {
    grid-template-columns: 1fr;
    min-height: 0;
    margin-top: 0;
  }

  .art {
    min-height: 0;
    padding: var(--space-5) var(--space-6);
  }

  .panels,
  .tagline {
    display: none;
  }

  .form-side {
    padding: var(--space-6);
  }

  .form-side h1 {
    font-size: var(--text-2xl);
  }
}
</style>
