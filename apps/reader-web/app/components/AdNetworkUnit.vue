<script setup lang="ts">
import { networkSize } from '~/utils/ads'

/** An ad of the network, in a room that doesn't change. */
const props = defineProps<{ client: string, unit: string }>()
const emit = defineEmits<{ empty: [] }>()
const { load, push } = useAdNetwork()

const room = ref<HTMLElement | null>(null)
let observer: MutationObserver | undefined
let gone = false
onMounted(async () => {
  const el = room.value!
  const { width, height } = networkSize(el.offsetWidth)
  el.style.height = `${height}px`
  if (!await load(props.client)) return emit('empty')
  if (gone) return
  const ins = document.createElement('ins')
  ins.className = 'adsbygoogle'
  Object.assign(ins.style, { display: 'inline-block', width: `${width}px`, height: `${height}px` })
  Object.assign(ins.dataset, {
    adClient: props.client,
    adSlot: props.unit,
    // as if for a teenager: no personalization, and the stricter rules
    tagForAgeTreatment: '2',
  })
  observer = new MutationObserver(() => {
    if (ins.dataset.adStatus === 'unfilled') emit('empty')
  })
  observer.observe(ins, { attributes: true, attributeFilter: ['data-ad-status'] })
  el.append(ins)
  push()
})
onBeforeUnmount(() => {
  gone = true
  observer?.disconnect()
})
</script>

<template>
  <div
    ref="room"
    class="room"
  />
</template>

<style scoped>
.room {
  overflow: hidden;
  text-align: center;
}
</style>
