<script setup lang="ts">
import { Download as DownloadIcon, Trash2 } from 'lucide-vue-next'

/** Chapters kept in this browser. Works offline: asks nothing from the API. */
definePageMeta({ middleware: 'auth' })
useHead({ title: 'Downloads — Mangytoons' })
const { items, total, waiting, coming, paused, cancel, resume, accessUntil, remove } = useDownloads()
const toast = useUiToast()
const works = computed(() => byWork(items.value))
const open = computed(() => accessOn(accessUntil.value))

const inApp = isApp()
const { parts } = useSiteParts()
const confirming = ref(false)
async function erase(ids: string[], done: string) {
  try {
    await remove(ids)
    toast.push({ title: done, tone: 'ok' })
  }
  catch (e) {
    toast.push({ title: 'Não foi possível apagar', description: errorMessage(e), tone: 'danger' })
  }
  confirming.value = false
}
</script>

<template>
  <div class="page">
    <header class="head">
      <div>
        <h1>Downloads</h1>
        <p
          v-if="items.length"
          class="muted"
        >
          {{ items.length === 1 ? '1 capítulo' : `${items.length} capítulos` }} neste aparelho · {{ fileSize(total) }}
        </p>
      </div>
      <UiButton
        v-if="items.length"
        size="sm"
        variant="danger"
        :icon="Trash2"
        @click="confirming = true"
      >
        Apagar tudo
      </UiButton>
    </header>

    <section
      v-if="waiting.length"
      class="card"
      aria-labelledby="fila"
    >
      <h2 id="fila">
        {{ waiting.length === 1 ? '1 capítulo na fila' : `${waiting.length} capítulos na fila` }}
      </h2>
      <p v-if="!paused">
        Baixando {{ waiting[0]!.label }} · {{ Math.round((coming[waiting[0]!.id] ?? 0) * 100) }}%
      </p>
      <p
        class="muted"
        role="status"
      >
        {{ paused || 'Se fechar, a fila continua quando você voltar.' }}
      </p>
      <div class="actions">
        <UiButton
          v-if="paused"
          size="sm"
          @click="resume"
        >
          Continuar agora
        </UiButton>
        <UiButton
          size="sm"
          variant="ghost"
          @click="cancel()"
        >
          Cancelar a fila
        </UiButton>
      </div>
    </section>

    <UiEmptyState
      v-if="!items.length && !waiting.length"
      title="Nenhum capítulo baixado"
      :description="parts.sales ? 'Assinantes podem baixar capítulos na página da obra e ler sem internet.' : 'Os downloads não estão abertos para todos agora. Quando você puder baixar, o botão aparece na lista de capítulos da obra.'"
      :icon="DownloadIcon"
    >
      <UiButton
        v-if="!inApp && parts.sales"
        to="/assinatura"
      >
        Ver a assinatura
      </UiButton>
    </UiEmptyState>
    <template v-else-if="items.length">
      <p class="muted">
        Cada download dura {{ KEEP_DAYS }} dias. Tudo é apagado quando você sai da conta ou quando a assinatura termina.
      </p>
      <p
        v-if="!open"
        class="note"
        role="status"
      >
        Sua assinatura parece ter terminado. Conecte-se à internet para conferirmos.
      </p>
      <section
        v-for="w in works"
        :key="w.id"
        class="card"
        :aria-labelledby="`obra-${w.id}`"
      >
        <h2 :id="`obra-${w.id}`">
          <NuxtLink :to="`/obras/${w.slug}`">{{ w.title }}</NuxtLink>
        </h2>
        <ul>
          <li
            v-for="d in w.items"
            :key="d.id"
          >
            <NuxtLink
              :to="`/ler/${d.id}`"
              class="chapter"
            >
              <strong>{{ chapterLabel(d.chapter) }}</strong>
              <span class="muted">{{ fileSize(d.size) }} · {{ daysLeft(d) === 1 ? 'até amanhã' : `por mais ${daysLeft(d)} dias` }}</span>
            </NuxtLink>
            <UiButton
              variant="ghost"
              size="sm"
              class="btn-icon"
              :aria-label="`Apagar ${chapterLabel(d.chapter)} de ${w.title}`"
              @click="erase([d.id], 'Download apagado')"
            >
              <Trash2
                :size="18"
                aria-hidden="true"
              />
            </UiButton>
          </li>
        </ul>
      </section>
    </template>

    <UiDialog
      v-model:open="confirming"
      title="Apagar todos os downloads?"
      description="Seu progresso de leitura continua salvo. Você pode baixar de novo enquanto for assinante."
      size="sm"
    >
      <template #footer>
        <UiButton
          variant="ghost"
          @click="confirming = false"
        >
          Cancelar
        </UiButton>
        <UiButton
          variant="danger"
          @click="erase(items.map(d => d.id), 'Downloads apagados')"
        >
          Apagar tudo
        </UiButton>
      </template>
    </UiDialog>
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

.head {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
  align-items: center;
  justify-content: space-between;
}

h1,
h2,
p {
  margin: 0;
  overflow-wrap: anywhere;
}

h2 {
  font-size: var(--text-lg);
}

h2 a {
  color: inherit;
  text-decoration: none;
}

.card {
  display: grid;
  gap: var(--space-3);
}

ul {
  display: grid;
  gap: var(--space-2);
  margin: 0;
  padding: 0;
  list-style: none;
}

li {
  display: flex;
  gap: var(--space-2);
  align-items: center;
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}

.chapter {
  display: grid;
  flex: 1;
  gap: var(--space-1);
  min-width: 0;
  padding-block: var(--space-2);
  color: inherit;
  overflow-wrap: anywhere;
  text-decoration: none;
}

.muted {
  color: var(--muted);
  font-size: var(--text-sm);
}

.note {
  padding: var(--space-3);
  border-radius: var(--radius-md);
  background: var(--surface-2);
}
</style>
