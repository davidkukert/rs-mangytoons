<script setup lang="ts">
import { ArrowLeft, ArrowRight, Flag, MessageCircle } from 'lucide-vue-next'
import type { ReaderChapter } from '~/graphql/types'
import type { PlaceAds } from '~/utils/ads'

/**
 * End of a chapter: the next one (with the work's cover), the way back to the
 * work and, when enabled, opening the next chapter by itself after a short
 * countdown that can be cancelled.
 */
const props = defineProps<{
  chapter: ReaderChapter
  /** the card is on screen */
  active: boolean
  autoAdvance: boolean
  /** how many comments; null where they are off */
  comments: number | null
  promo: PlaceAds | null
}>()
const emit = defineEmits<{ next: [], report: [], comments: [] }>()

const SECONDS = 5
const left = ref<number | null>(null)
let timer: ReturnType<typeof setInterval> | undefined

function stop() {
  clearInterval(timer)
  left.value = null
}

watch(() => props.active && props.autoAdvance && !!props.chapter.next, (run) => {
  stop()
  if (!run) return
  left.value = SECONDS
  timer = setInterval(() => {
    left.value = (left.value ?? 1) - 1
    if (left.value <= 0) {
      stop()
      emit('next')
    }
  }, 1000)
}, { immediate: true })
onBeforeUnmount(stop)
</script>

<template>
  <section
    class="reader-end"
    aria-labelledby="fim-capitulo"
  >
    <p
      id="fim-capitulo"
      class="eyebrow"
    >
      Fim de {{ chapterLabel(chapter) }}
    </p>
    <p
      v-if="chapter.groups?.length"
      class="credit"
    >
      Traduzido por
      <template
        v-for="(g, i) in chapter.groups"
        :key="g.slug"
      >
        {{ i ? ' e ' : '' }}<NuxtLink :to="`/grupos/${g.slug}`">{{ g.name }}</NuxtLink>
      </template>
    </p>
    <template v-if="chapter.next">
      <div class="next">
        <WorkCover
          v-if="chapter.work"
          class="thumb"
          :cover="chapter.work.cover"
          :title="chapter.work.title"
          sizes="4rem"
          decorative
        />
        <div>
          <p class="label">
            Próximo capítulo
          </p>
          <p class="title">
            {{ chapterLabel(chapter.next) }}
          </p>
        </div>
      </div>
      <UiButton
        variant="primary"
        size="lg"
        block
        :icon-right="ArrowRight"
        @click="emit('next')"
      >
        Próximo: {{ chapterLabel(chapter.next) }}
      </UiButton>
      <p
        v-if="left !== null"
        class="countdown"
        role="status"
      >
        Abrindo em {{ left }} s…
        <button
          class="btn btn-link btn-sm"
          type="button"
          @click="stop"
        >
          Cancelar
        </button>
      </p>
    </template>
    <p
      v-else
      class="latest"
    >
      Você chegou ao capítulo mais recente. Adicione a obra à biblioteca para
      acompanhar as novidades.
    </p>
    <UiButton
      v-if="comments !== null"
      :icon="MessageCircle"
      @click="stop(); emit('comments')"
    >
      {{ comments ? `Comentários (${comments})` : 'Comentar' }}
    </UiButton>
    <UiButton
      v-if="chapter.work"
      :to="`/obras/${chapter.work.slug}`"
      variant="ghost"
      :icon="ArrowLeft"
    >
      Voltar para a obra
    </UiButton>
    <UiButton
      variant="ghost"
      size="sm"
      :icon="Flag"
      @click="stop(); emit('report')"
    >
      Relatar problema
    </UiButton>
    <AdSlot
      :ads="promo"
      position="CHAPTER_END"
    />
  </section>
</template>

<style scoped>
.reader-end {
  display: grid;
  gap: var(--space-4);
  justify-items: center;
  text-align: center;
}

.eyebrow {
  margin: 0;
}

.credit {
  margin: 0;
  color: var(--muted);
  font-size: var(--text-sm);
  overflow-wrap: anywhere;
}

.next {
  display: grid;
  grid-template-columns: var(--space-16) 1fr;
  gap: var(--space-4);
  align-items: center;
  width: 100%;
  text-align: left;
}

.label {
  margin: 0;
  font-size: var(--text-sm);
  color: var(--muted);
}

.title {
  margin: var(--space-0-5) 0 0;
  font-family: var(--font-display);
  font-size: var(--text-xl);
  font-weight: var(--weight-bold);
}

.countdown {
  margin: 0;
  color: var(--muted);
  font-size: var(--text-sm);
}

.latest {
  margin: 0;
  color: var(--muted);
}
</style>
