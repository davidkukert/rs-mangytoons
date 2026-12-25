<script setup lang="ts">
import { adsOrigin, bannerFor, type Banner, type PlaceAds } from '~/utils/ads'

/**
 * A banner of Adsterra. Its code runs in a frame from another address: it
 * can't reach this page nor take it elsewhere, only open a window on a click.
 */
const props = defineProps<{ banner: NonNullable<PlaceAds['banner']> }>()
const emit = defineEmits<{ empty: [] }>()

const room = ref<HTMLElement | null>(null)
const frame = ref<HTMLIFrameElement | null>(null)
const shown = shallowRef<Banner | null>(null)
/** wider than its place in a small phone: goes over the margins */
const over = ref(0)
const origin = adsOrigin()
const src = computed(() => shown.value && `${origin}/?k=${shown.value.key}&t=${shown.value.width}x${shown.value.height}`)

function listen(e: MessageEvent) {
  if (e.source === frame.value?.contentWindow && e.origin === origin && (e.data as { mangytoonsAd?: string } | null)?.mangytoonsAd === 'empty') emit('empty')
}
onMounted(() => {
  const width = room.value!.offsetWidth
  shown.value = bannerFor(props.banner, width, document.documentElement.clientWidth)
  if (!shown.value) return emit('empty')
  over.value = Math.max(0, (shown.value.width - width) / 2)
  window.addEventListener('message', listen)
})
onBeforeUnmount(() => window.removeEventListener('message', listen))
</script>

<template>
  <div
    ref="room"
    class="room"
  >
    <iframe
      v-if="shown && src"
      ref="frame"
      :src="src"
      :width="shown.width"
      :height="shown.height"
      :style="{ marginInline: `${-over}px` }"
      title="Anúncio"
      loading="lazy"
      sandbox="allow-scripts allow-same-origin allow-forms allow-popups allow-popups-to-escape-sandbox"
    />
  </div>
</template>

<style scoped>
.room {
  text-align: center;
}

iframe {
  display: inline-block;
  max-width: none;
  border: 0;
  vertical-align: top;
}
</style>
