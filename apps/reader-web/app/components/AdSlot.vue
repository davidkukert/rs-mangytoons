<script setup lang="ts">
import { adBox, type AdPosition, type ServedAd } from '~/utils/ads'

/** An ad, always said to be one. Counted when half of it stays a second on screen. */
const props = defineProps<{ ad: ServedAd | null, position: AdPosition }>()
const { count } = useAds()

const box = ref<HTMLElement | null>(null)
let observer: IntersectionObserver | undefined
let timer: ReturnType<typeof setTimeout> | undefined
function stop() {
  clearTimeout(timer)
  observer?.disconnect()
}
watch([box, () => props.ad?.id], ([el, id]) => {
  stop()
  if (!el || !id) return
  observer = new IntersectionObserver((entries) => {
    clearTimeout(timer)
    if (entries.at(-1)!.intersectionRatio < 0.5) return
    timer = setTimeout(() => {
      stop()
      count(id, props.position, 'VIEW')
    }, 1000)
  }, { threshold: 0.5 })
  observer.observe(el)
}, { flush: 'post' })
onBeforeUnmount(stop)

const style = computed(() => {
  if (!props.ad?.image) return undefined
  const wide = adBox(props.ad.image)
  const phone = adBox(props.ad.mobileImage ?? props.ad.image)
  return { '--w': wide.width, '--r': wide.ratio, '--phone-w': phone.width, '--phone-r': phone.ratio }
})
const outside = computed(() => props.ad?.linkUrl.startsWith('https://'))
/** Also with the middle button, which opens another tab. */
function onClick(e: MouseEvent) {
  if (props.ad && e.button < 2) count(props.ad.id, props.position, 'CLICK')
}
</script>

<template>
  <aside
    v-if="ad?.image"
    class="promo"
    aria-label="Publicidade"
    :style="style"
  >
    <p aria-hidden="true">
      Publicidade
    </p>
    <NuxtLink
      :to="ad.linkUrl"
      :target="outside ? '_blank' : undefined"
      :rel="outside ? 'sponsored noopener noreferrer' : 'sponsored'"
      @click="onClick"
      @auxclick="onClick"
    >
      <picture ref="box">
        <source
          v-if="ad.mobileImage"
          media="(width < 640px)"
          :srcset="ad.mobileImage.url"
        >
        <img
          :src="ad.image.url"
          :alt="ad.altText"
          decoding="async"
        >
      </picture>
      <span
        v-if="outside"
        class="sr-only"
      > (abre em outra aba)</span>
    </NuxtLink>
  </aside>
</template>

<style scoped>
.promo {
  width: min(100%, var(--w));
  margin-inline: auto;
}

p {
  margin: 0 0 var(--space-1);
  color: var(--muted);
  font-size: var(--text-xs);
  text-align: left;
}

a {
  display: block;
  border-radius: var(--radius-md);
}

picture {
  display: block;
  overflow: hidden;
  border-radius: var(--radius-md);
  background: var(--surface-2);
}

img {
  display: block;
  width: 100%;
  height: auto;
  aspect-ratio: var(--r);
}

@media (width < 640px) {
  .promo {
    width: min(100%, var(--phone-w));
  }

  img {
    aspect-ratio: var(--phone-r);
  }
}
</style>
