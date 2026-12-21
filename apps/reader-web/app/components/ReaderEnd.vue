<script setup lang="ts">
import type { ReaderChapter } from '~/graphql/types'

defineProps<{ chapter: ReaderChapter }>()
const emit = defineEmits<{ next: [] }>()
</script>

<template>
  <div class="reader-end">
    <p><strong>Fim de {{ chapterLabel(chapter) }}</strong></p>
    <button
      v-if="chapter.next"
      class="btn btn-primary"
      @click="emit('next')"
    >
      Próximo: {{ chapterLabel(chapter.next) }}
    </button>
    <p
      v-else
      class="muted"
    >
      Você chegou ao capítulo mais recente.
    </p>
    <NuxtLink
      v-if="chapter.work"
      class="btn btn-sm"
      :to="`/obras/${chapter.work.slug}`"
    >
      Voltar para a obra
    </NuxtLink>
  </div>
</template>

<style scoped>
.reader-end {
  display: grid;
  gap: 0.75rem;
  justify-items: center;
}
</style>
