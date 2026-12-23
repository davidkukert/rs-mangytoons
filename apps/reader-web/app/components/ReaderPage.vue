<script setup lang="ts">
import { ImageOff, RotateCw } from 'lucide-vue-next'
import type { Image } from '~/graphql/types'

/**
 * One chapter page. Its box keeps the image's aspect ratio before it loads
 * (no layout jumps), shows a placeholder while loading and, on failure, a
 * "try again" button for this page only.
 */
const props = defineProps<{
  image: Image
  /** the original or one of its copies */
  src: string
  number: number
  total: number
  imgStyle: Record<string, string>
  eager?: boolean
}>()
const emit = defineEmits<{ retry: [number] }>()

/** what pageImageStyle needs to know about this image */
const dimensions = computed(() => ({
  '--page-ratio': String(props.image.width / props.image.height),
  '--page-natural': `${props.image.width}px`,
}))

const state = ref<'loading' | 'loaded' | 'error'>('loading')
watch(() => props.image.url, () => {
  state.value = 'loading'
})

/** a copy that doesn't load gives way to the original */
const failedCopy = ref('')
const source = computed(() => (props.src === failedCopy.value ? props.image.url : props.src))
function onError() {
  if (source.value === props.image.url) state.value = 'error'
  else failedCopy.value = props.src
}

/** remount the image (requests it again) and ask for fresh signed URLs */
function retry() {
  state.value = 'loading'
  emit('retry', props.number)
}
</script>

<template>
  <figure
    class="reader-page"
    :class="state"
    :data-page="number"
    :style="dimensions"
  >
    <img
      v-if="state !== 'error'"
      :src="source"
      :width="image.width"
      :height="image.height"
      :alt="`Página ${number} de ${total}`"
      :loading="eager ? 'eager' : 'lazy'"
      decoding="async"
      draggable="false"
      :style="imgStyle"
      @load="state = 'loaded'"
      @error="onError"
    >
    <div
      v-else
      class="failed"
      role="alert"
      :style="{ ...imgStyle, aspectRatio: `${image.width} / ${image.height}` }"
    >
      <ImageOff
        :size="28"
        aria-hidden="true"
      />
      <p>A página {{ number }} não carregou.</p>
      <button
        class="btn btn-sm"
        type="button"
        @click.stop="retry"
      >
        <RotateCw
          :size="16"
          aria-hidden="true"
        />
        Tentar novamente
      </button>
    </div>
  </figure>
</template>

<style scoped>
.reader-page {
  margin: 0;
  display: flex;
  justify-content: center;
}

.reader-page img {
  display: block;
  flex: none;
  user-select: none;
  -webkit-user-drag: none;
}

/* the box is sized by width/height attributes + CSS; shimmer until loaded */
.reader-page.loading img {
  background: linear-gradient(100deg, var(--surface-2) 40%, var(--surface-3) 50%, var(--surface-2) 60%) 0 0 / 200% 100%;
  animation: ui-shimmer 1.4s linear infinite;
}

.failed {
  display: grid;
  place-content: center;
  justify-items: center;
  gap: var(--space-3);
  min-height: 12rem;
  padding: var(--space-6);
  background: var(--surface);
  border: var(--border-width) dashed var(--border-strong);
  color: var(--muted);
  text-align: center;
}

.failed p {
  margin: 0;
}

@media (prefers-reduced-motion: reduce) {
  .reader-page.loading img {
    animation: none;
  }
}
</style>
