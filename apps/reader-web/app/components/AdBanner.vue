<script setup lang="ts">
import { bannerSize, type PlaceAds } from '~/utils/ads'

/**
 * A banner of A-ADS: a page of theirs, in a frame. It can't reach this page nor
 * take it elsewhere, only open a window on a click.
 */
const props = defineProps<{ banner: NonNullable<PlaceAds['banner']> }>()
const emit = defineEmits<{ empty: [] }>()

const room = ref<HTMLElement | null>(null)
const size = shallowRef<ReturnType<typeof bannerSize>>(null)
/** wider than its place in a small phone: goes over the margins */
const over = ref(0)
const src = computed(() => size.value && `https://acceptable.a-ads.com/${encodeURIComponent(props.banner.unit)}/?size=${size.value.width}x${size.value.height}`)

onMounted(() => {
  const width = room.value!.offsetWidth
  size.value = bannerSize(props.banner.phoneTall, width, document.documentElement.clientWidth)
  if (!size.value) return emit('empty')
  over.value = Math.max(0, (size.value.width - width) / 2)
})
</script>

<template>
  <div
    ref="room"
    class="room"
  >
    <!-- they look for data-aa, and count by site: they get its address, never the page -->
    <iframe
      v-if="size && src"
      :src="src"
      :data-aa="banner.unit"
      :width="size.width"
      :height="size.height"
      :style="{ marginInline: `${-over}px` }"
      title="Anúncio"
      loading="lazy"
      referrerpolicy="strict-origin"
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
