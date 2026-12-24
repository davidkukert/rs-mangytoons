<script setup lang="ts">
import { Download, Smartphone } from 'lucide-vue-next'

/** Where to get the Android app, when this site offers it (docs/frontend/android.md). */
useHead({ title: 'Aplicativo — Mangytoons' })
const inApp = isApp()
const { parts } = useSiteParts()
const offered = offeredApp()
const release = useAsync(async () => (offered ? parseRelease(await (await fetch('/app/release.json', { cache: 'no-store', signal: AbortSignal.timeout(20_000) })).json()) : null))
const r = computed(() => release.data.value)
const copied = ref(false)
async function copy(text: string) {
  copied.value = await navigator.clipboard.writeText(text).then(() => true, () => false)
}
</script>

<template>
  <div class="page">
    <h1>Mangytoons para Android</h1>
    <UiEmptyState
      v-if="inApp"
      title="Você já está no aplicativo"
      :icon="Smartphone"
    />
    <UiEmptyState
      v-else-if="!offered"
      title="O aplicativo ainda não está disponível"
      description="Enquanto isso, o site funciona em qualquer celular."
      :icon="Smartphone"
    >
      <UiButton to="/catalogo">
        Ver o catálogo
      </UiButton>
    </UiEmptyState>
    <StateBlock
      v-else
      :pending="release.pending.value"
      :error="release.error.value"
      :empty="!r"
      empty-text="O aplicativo não pôde ser encontrado. Tente mais tarde."
      @retry="release.refresh"
    >
      <template v-if="r">
        <p>O mesmo site, com avisos no celular{{ parts.sales ? ' e leitura sem internet para assinantes' : '' }}. Precisa do Android 8 ou mais novo.</p>
        <div>
          <a
            class="btn btn-primary btn-lg"
            :href="`/app/${r.file}`"
            download
          >
            <Download
              :size="18"
              aria-hidden="true"
            />
            Baixar a versão {{ r.version }}
          </a>
          <p class="muted">
            {{ fileSize(r.size) }}
          </p>
        </div>

        <section
          class="card"
          aria-labelledby="como-instalar"
        >
          <h2 id="como-instalar">
            Como instalar
          </h2>
          <ol>
            <li>Toque em “Baixar” neste celular e abra o arquivo quando terminar.</li>
            <li>O Android pergunta se você confia no navegador para instalar aplicativos. Toque em “Configurações” e permita.</li>
            <li>Volte e toque em “Instalar”.</li>
            <li>Depois, você pode retirar essa permissão do navegador.</li>
          </ol>
          <p>Para atualizar, faça o mesmo: a versão nova entra por cima, sem perder nada.</p>
        </section>

        <section
          class="card"
          aria-labelledby="conferir"
        >
          <h2 id="conferir">
            Conferir o arquivo
          </h2>
          <p>Baixe só daqui. Se quiser ter certeza de que o arquivo é este, o código SHA-256 dele deve ser:</p>
          <code>{{ r.sha256 }}</code>
          <UiButton
            size="sm"
            @click="copy(r.sha256)"
          >
            {{ copied ? 'Copiado' : 'Copiar o código' }}
          </UiButton>
        </section>
      </template>
    </StateBlock>
  </div>
</template>

<style scoped>
.page {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-5);
  max-width: 44rem;
  margin: 0 auto;
}

h1,
h2,
p {
  margin: 0;
}

h2 {
  font-size: var(--text-lg);
}

.card {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-3);
  justify-items: start;
}

ol {
  display: grid;
  gap: var(--space-2);
  margin: 0;
  padding-left: var(--space-5);
}

code {
  padding: var(--space-3);
  border-radius: var(--radius-md);
  background: var(--surface-2);
  font-size: var(--text-sm);
  overflow-wrap: anywhere;
}

.muted {
  margin-top: var(--space-2);
  color: var(--muted);
  font-size: var(--text-sm);
}
</style>
