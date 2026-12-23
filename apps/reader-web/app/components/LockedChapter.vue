<script setup lang="ts">
import { LockKeyhole } from 'lucide-vue-next'
import type { ReaderChapter } from '~/graphql/types'

/** In place of the pages while the chapter is only for subscribers. */
const props = defineProps<{ chapter: ReaderChapter }>()
const { signedIn } = useSession()
/** The rules of the store: the app sells nothing and doesn't say where to buy. */
const inApp = isApp()
const when = computed(() => props.chapter.freeAt && new Date(props.chapter.freeAt).toLocaleString('pt-BR', { day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' }))
</script>

<template>
  <section class="locked">
    <LockKeyhole
      :size="40"
      aria-hidden="true"
    />
    <h1>Por enquanto, só para assinantes</h1>
    <p>
      <strong>{{ chapter.work?.title }}</strong> · {{ chapterLabel(chapter) }}
    </p>
    <p v-if="when">
      Este capítulo fica grátis para todos em <time :datetime="chapter.freeAt!">{{ when }}</time>.
    </p>
    <div class="actions">
      <UiButton
        v-if="!inApp"
        variant="primary"
        to="/assinatura"
      >
        Ler agora como assinante
      </UiButton>
      <UiButton
        v-if="!signedIn"
        :to="{ path: '/entrar', query: { next: $route.fullPath } }"
      >
        Já sou assinante
      </UiButton>
      <UiButton
        v-if="chapter.work"
        variant="ghost"
        :to="`/obras/${chapter.work.slug}`"
      >
        Voltar para a obra
      </UiButton>
    </div>
  </section>
</template>

<style scoped>
.locked {
  display: grid;
  gap: var(--space-4);
  justify-items: center;
  align-content: center;
  max-width: 36rem;
  min-height: 100vh;
  margin: 0 auto;
  padding: var(--space-6) var(--space-4);
  text-align: center;
}

.locked > svg {
  color: var(--accent);
}

h1,
p {
  margin: 0;
  overflow-wrap: anywhere;
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  justify-content: center;
}
</style>
