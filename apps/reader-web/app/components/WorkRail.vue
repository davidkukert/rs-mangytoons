<script setup lang="ts" generic="T extends { id: string }">
import { ChevronLeft, ChevronRight } from 'lucide-vue-next'

/**
 * Horizontal rail of cards: native scrolling with snap points (touch and
 * trackpad), drag to scroll with the mouse, and previous/next buttons that
 * move one screenful. Items are rendered through the `item` slot.
 */
const props = withDefaults(defineProps<{
  title: string
  headingId: string
  items: T[]
  /** "see all" link */
  moreTo?: string
  moreLabel?: string
  /** card width: `poster` (covers) or `wide` (continue reading) */
  size?: 'poster' | 'wide'
}>(), { moreLabel: 'Ver todos', size: 'poster' })

const track = ref<HTMLElement | null>(null)
const atStart = ref(true)
const atEnd = ref(true)

function update() {
  const el = track.value
  if (!el) return
  atStart.value = el.scrollLeft <= 1
  atEnd.value = el.scrollLeft + el.clientWidth >= el.scrollWidth - 1
}

function page(direction: 1 | -1) {
  const el = track.value
  if (!el) return
  const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches
  el.scrollBy({ left: direction * el.clientWidth * 0.85, behavior: reduce ? 'auto' : 'smooth' })
}

// drag to scroll (mouse only: touch already scrolls natively)
let drag: { x: number, left: number, moved: boolean } | null = null
function onPointerDown(e: PointerEvent) {
  if (e.pointerType !== 'mouse' || e.button !== 0 || !track.value) return
  drag = { x: e.clientX, left: track.value.scrollLeft, moved: false }
}
function onPointerMove(e: PointerEvent) {
  if (!drag || !track.value) return
  const dx = e.clientX - drag.x
  if (!drag.moved && Math.abs(dx) < 6) return
  if (!drag.moved) {
    drag.moved = true
    track.value.setPointerCapture(e.pointerId)
    track.value.classList.add('dragging')
  }
  track.value.scrollLeft = drag.left - dx
}
function onPointerUp(e: PointerEvent) {
  if (!drag || !track.value) return
  if (drag.moved) {
    track.value.releasePointerCapture(e.pointerId)
    track.value.classList.remove('dragging')
    // the click that ends a drag must not open the card under the pointer
    track.value.addEventListener('click', ev => ev.preventDefault(), { capture: true, once: true })
  }
  drag = null
}

let observer: ResizeObserver | undefined
onMounted(() => {
  update()
  observer = new ResizeObserver(update)
  if (track.value) observer.observe(track.value)
})
onBeforeUnmount(() => observer?.disconnect())
watch(() => props.items.length, () => nextTick(update))
</script>

<template>
  <section
    class="rail"
    :aria-labelledby="headingId"
  >
    <div class="head">
      <h2 :id="headingId">
        {{ title }}
      </h2>
      <div class="tools">
        <NuxtLink
          v-if="moreTo"
          :to="moreTo"
          class="more"
        >
          {{ moreLabel }}
        </NuxtLink>
        <span
          v-if="!(atStart && atEnd)"
          class="arrows"
        >
          <button
            class="btn btn-ghost btn-icon btn-sm"
            type="button"
            :aria-label="`Anteriores em ${title}`"
            :disabled="atStart"
            @click="page(-1)"
          >
            <ChevronLeft
              :size="18"
              aria-hidden="true"
            />
          </button>
          <button
            class="btn btn-ghost btn-icon btn-sm"
            type="button"
            :aria-label="`Próximos em ${title}`"
            :disabled="atEnd"
            @click="page(1)"
          >
            <ChevronRight
              :size="18"
              aria-hidden="true"
            />
          </button>
        </span>
      </div>
    </div>
    <ul
      ref="track"
      class="track"
      :class="size"
      @scroll.passive="update"
      @pointerdown="onPointerDown"
      @pointermove="onPointerMove"
      @pointerup="onPointerUp"
      @pointercancel="onPointerUp"
    >
      <li
        v-for="(item, i) in items"
        :key="item.id"
      >
        <slot
          name="item"
          :item="item"
          :index="i"
        />
      </li>
    </ul>
  </section>
</template>

<style scoped>
.rail {
  margin-bottom: var(--space-10);
}

.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-4);
  margin-bottom: var(--space-3);
}

.head h2 {
  margin: 0;
  font-size: var(--text-xl);
}

.tools {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}

.more {
  font-size: var(--text-sm);
  font-weight: var(--weight-semibold);
}

.arrows {
  display: flex;
  gap: var(--space-1);
}

/* full bleed on small screens: the rail scrolls to the screen edges */
.track {
  --card-w: clamp(8.5rem, 36vw, 11rem);

  list-style: none;
  margin: 0 calc(-1 * var(--container-gutter));
  padding: var(--space-1) var(--container-gutter) var(--space-3);
  display: grid;
  grid-auto-flow: column;
  grid-auto-columns: var(--card-w);
  gap: var(--space-4);
  overflow-x: auto;
  overscroll-behavior-x: contain;
  scroll-snap-type: x mandatory;
  scroll-padding-inline: var(--container-gutter);
  scrollbar-width: thin;
}

.track.wide {
  --card-w: min(20rem, 80vw);
}

.track > li {
  scroll-snap-align: start;
}

.track.dragging {
  cursor: grabbing;
  scroll-snap-type: none;
  user-select: none;
}

@media (width < 768px) {
  .arrows {
    display: none;
  }
}
</style>
