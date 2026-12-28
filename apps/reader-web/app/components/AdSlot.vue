<script setup lang="ts">
import { adBox, framesAreApart, type AdPosition, type PlaceAds } from '~/utils/ads'

/** An ad, always said to be one. Counted when half of it stays a second on screen. */
const props = defineProps<{ ads: PlaceAds | null, position: AdPosition }>()
const ad = computed(() => props.ads?.ad ?? null)
const { count } = useAds()
const { choices, offered, possible } = useAdNetwork()

// the network, for who accepted it; otherwise, or when it has nothing, the own ad
// the choice is of this browser: the page of the server doesn't know it
const here = ref(false)
onMounted(() => (here.value = true))
const network = computed(() => (here.value && possible() ? props.ads?.network ?? null : null))
const banner = computed(() => (here.value && framesAreApart() ? props.ads?.banner ?? null : null))
const empty = ref(false)
watch(() => props.ads, () => (empty.value = false))
watchEffect(() => {
  if (banner.value) offered.value = 'aads'
  else if (network.value) offered.value = 'google'
})
const over = computed(() => empty.value && !!ad.value)
const showBanner = computed(() => !!banner.value && choices.value.aads === 'yes' && !over.value)
const showNetwork = computed(() => !!network.value && choices.value.google === 'yes' && !over.value)

const box = ref<HTMLElement | null>(null)
let observer: IntersectionObserver | undefined
let timer: ReturnType<typeof setTimeout> | undefined
function stop() {
  clearTimeout(timer)
  observer?.disconnect()
}
watch([box, () => ad.value?.id], ([el, id]) => {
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
  if (!ad.value?.image) return undefined
  const wide = adBox(ad.value.image)
  const phone = adBox(ad.value.mobileImage ?? ad.value.image)
  return { '--w': wide.width, '--r': wide.ratio, '--phone-w': phone.width, '--phone-r': phone.ratio }
})
const outside = computed(() => ad.value?.linkUrl.startsWith('https://'))
/** Also with the middle button, which opens another tab. */
function onClick(e: MouseEvent) {
  if (ad.value && e.button < 2) count(ad.value.id, props.position, 'CLICK')
}
</script>

<template>
  <aside
    v-if="banner && showBanner"
    class="promo network"
    :class="{ empty }"
    aria-label="Publicidade"
  >
    <p aria-hidden="true">
      Publicidade
    </p>
    <AdBanner
      :banner="banner"
      @empty="empty = true"
    />
  </aside>
  <aside
    v-else-if="network && showNetwork"
    class="promo network"
    :class="{ empty }"
    aria-label="Publicidade"
  >
    <p aria-hidden="true">
      Publicidade
    </p>
    <AdNetworkUnit
      :client="network.client"
      :unit="network.slot"
      @empty="empty = true"
    />
  </aside>
  <aside
    v-else-if="ad?.image"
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

.network {
  width: min(100%, 728px);
}

/* nothing came: the room stays, so the page doesn't move */
.empty {
  visibility: hidden;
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
  .promo:not(.network) {
    width: min(100%, var(--phone-w));
  }

  img {
    aspect-ratio: var(--phone-r);
  }
}
</style>
