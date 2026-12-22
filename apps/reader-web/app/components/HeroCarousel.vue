<script setup lang="ts">
import { ChevronLeft, ChevronRight, Pause, Play } from 'lucide-vue-next'
import type { FeaturedWork } from '~/graphql/types'

/**
 * Featured works carousel (WAI-ARIA APG "carousel" pattern):
 * - advances every 7 s, pauses while hovered or focused and has a visible
 *   pause button; never moves by itself with `prefers-reduced-motion`;
 * - previous/next buttons and one button per slide;
 * - the slide region is announced politely only while not rotating.
 */
const props = defineProps<{
  works: FeaturedWork[]
  /** where "Continuar" goes, per work id (signed-in readers with progress) */
  resume?: Record<string, string>
}>()

const INTERVAL = 7000
const index = ref(0)
const playing = ref(true)
const hovered = ref(false)
const focused = ref(false)
const reducedMotion = ref(false)

const current = computed(() => props.works[index.value] ?? props.works[0])
const rotating = computed(() => playing.value && !reducedMotion.value && props.works.length > 1)
const moving = computed(() => rotating.value && !hovered.value && !focused.value)

function go(i: number) {
  const n = props.works.length
  if (n) index.value = (i + n) % n
}

let timer: ReturnType<typeof setInterval> | undefined
watch(moving, (on) => {
  clearInterval(timer)
  if (on) timer = setInterval(() => go(index.value + 1), INTERVAL)
})

let media: MediaQueryList | undefined
function onMotion() {
  reducedMotion.value = !!media?.matches
}
onMounted(() => {
  media = matchMedia('(prefers-reduced-motion: reduce)')
  onMotion()
  media.addEventListener('change', onMotion)
  if (moving.value) timer = setInterval(() => go(index.value + 1), INTERVAL)
})
onBeforeUnmount(() => {
  clearInterval(timer)
  media?.removeEventListener('change', onMotion)
})

function onFocusOut(e: FocusEvent) {
  const root = e.currentTarget as HTMLElement
  if (!root.contains(e.relatedTarget as Node | null)) focused.value = false
}

const readTo = computed(() => {
  const w = current.value
  if (!w) return null
  const resume = props.resume?.[w.id]
  if (resume) return { to: resume, label: 'Continuar' }
  const first = w.chapters.nodes[0]
  return first ? { to: `/ler/${first.id}`, label: 'Ler agora' } : null
})
</script>

<template>
  <section
    v-if="current"
    class="hero"
    aria-roledescription="carrossel"
    aria-label="Em destaque"
    @mouseenter="hovered = true"
    @mouseleave="hovered = false"
    @focusin="focused = true"
    @focusout="onFocusOut"
  >
    <div
      class="backdrop"
      aria-hidden="true"
    >
      <img
        v-if="current.cover"
        :key="current.id"
        :src="smallestUrl(current.cover)"
        alt=""
        class="backdrop-img"
      >
    </div>

    <div
      class="slides"
      :aria-live="rotating ? 'off' : 'polite'"
    >
      <Transition
        name="slide"
        mode="out-in"
      >
        <article
          :key="current.id"
          class="slide"
          aria-roledescription="destaque"
          :aria-label="`${index + 1} de ${works.length}: ${current.title}`"
        >
          <NuxtLink
            :to="`/obras/${current.slug}`"
            class="poster"
            tabindex="-1"
            aria-hidden="true"
          >
            <WorkCover
              :cover="current.cover"
              :title="current.title"
              sizes="(max-width: 47.99rem) 7rem, 13rem"
              eager
              decorative
            />
          </NuxtLink>
          <div class="info">
            <p class="eyebrow">
              Em destaque · {{ WORK_TYPE_LABEL[current.type] ?? current.type }}
            </p>
            <h2 class="title">
              {{ current.title }}
            </h2>
            <ul
              v-if="current.genres.length"
              class="genres"
              aria-label="Gêneros"
            >
              <li
                v-for="g in current.genres.slice(0, 3)"
                :key="g.id"
              >
                <UiChip :to="`/catalogo?genero=${g.id}`">
                  {{ g.name }}
                </UiChip>
              </li>
            </ul>
            <p class="synopsis">
              {{ current.synopsis }}
            </p>
            <div class="actions">
              <UiButton
                v-if="readTo"
                :to="readTo.to"
                variant="primary"
                size="lg"
                :aria-label="`${readTo.label}: ${current.title}`"
              >
                {{ readTo.label }}
              </UiButton>
              <UiButton
                :to="`/obras/${current.slug}`"
                size="lg"
              >
                Detalhes<span class="sr-only"> de {{ current.title }}</span>
              </UiButton>
            </div>
          </div>
        </article>
      </Transition>
    </div>

    <div
      v-if="works.length > 1"
      class="controls"
    >
      <button
        v-if="!reducedMotion"
        class="btn btn-ghost btn-icon btn-sm"
        type="button"
        :aria-label="playing ? 'Pausar destaques' : 'Retomar destaques'"
        @click="playing = !playing"
      >
        <component
          :is="playing ? Pause : Play"
          :size="16"
          aria-hidden="true"
        />
      </button>
      <button
        class="btn btn-ghost btn-icon btn-sm"
        type="button"
        aria-label="Destaque anterior"
        @click="go(index - 1)"
      >
        <ChevronLeft
          :size="18"
          aria-hidden="true"
        />
      </button>
      <span class="dots">
        <button
          v-for="(w, i) in works"
          :key="w.id"
          class="dot"
          type="button"
          :aria-label="`Destaque ${i + 1}: ${w.title}`"
          :aria-current="i === index ? 'true' : undefined"
          @click="go(i)"
        />
      </span>
      <button
        class="btn btn-ghost btn-icon btn-sm"
        type="button"
        aria-label="Próximo destaque"
        @click="go(index + 1)"
      >
        <ChevronRight
          :size="18"
          aria-hidden="true"
        />
      </button>
    </div>
  </section>
</template>

<style scoped>
.hero {
  position: relative;
  isolation: isolate;
  overflow: hidden;
  margin-bottom: var(--space-10);
  border-radius: var(--radius-xl);
  background: var(--surface);
  border: var(--border-width) solid var(--border);
}

.backdrop {
  position: absolute;
  inset: 0;
  z-index: -1;
}

.backdrop-img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  filter: blur(40px) saturate(1.3);
  transform: scale(1.2);
  opacity: 0.45;
}

/* keeps the text readable on any cover, in every theme */
.backdrop::after {
  content: '';
  position: absolute;
  inset: 0;
  background: linear-gradient(90deg, var(--surface) 30%, color-mix(in srgb, var(--surface) 55%, transparent));
}

.slide {
  display: grid;
  grid-template-columns: minmax(9rem, 13rem) 1fr;
  gap: var(--space-8);
  align-items: center;
  padding: var(--space-8) var(--space-8) var(--space-16);
  min-height: 24rem;
}

.poster {
  display: block;
  border-radius: var(--radius-md);
  box-shadow: var(--shadow-lg);
}

.info {
  min-width: 0;
  max-width: 40rem;
}

.eyebrow {
  margin: 0 0 var(--space-2);
  color: var(--accent-text);
}

.title {
  margin: 0 0 var(--space-3);
  font-size: var(--text-4xl);
  line-height: var(--leading-tight);
}

.genres {
  list-style: none;
  margin: 0 0 var(--space-3);
  padding: 0;
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}

.synopsis {
  margin: 0 0 var(--space-6);
  color: var(--muted);
  font-size: var(--text-lg);
  overflow: hidden;
  display: -webkit-box;
  -webkit-line-clamp: 3;
  line-clamp: 3;
  -webkit-box-orient: vertical;
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
}

.controls {
  position: absolute;
  right: var(--space-4);
  bottom: var(--space-3);
  display: flex;
  align-items: center;
  gap: var(--space-1);
}

.dots {
  display: flex;
  gap: var(--space-1);
  padding: 0 var(--space-1);
}

/* 24px hit area around an 8px dot (WCAG 2.5.8) */
.dot {
  width: var(--space-6);
  height: var(--space-6);
  padding: 0;
  border: 0;
  background: none;
  cursor: pointer;
  display: grid;
  place-items: center;
  border-radius: var(--radius-full);
}

.dot::before {
  content: '';
  width: var(--space-2);
  height: var(--space-2);
  border-radius: var(--radius-full);
  background: var(--border-strong);
  transition: width var(--duration-base) var(--ease-out), background var(--duration-base) var(--ease-out);
}

.dot[aria-current='true']::before {
  width: var(--space-5);
  background: var(--accent);
}

.dot:focus-visible {
  outline: 2px solid var(--focus);
}

.slide-enter-active,
.slide-leave-active {
  transition: opacity var(--duration-slow) var(--ease-out), transform var(--duration-slow) var(--ease-out);
}

.slide-enter-from {
  opacity: 0;
  transform: translateX(var(--space-4));
}

.slide-leave-to {
  opacity: 0;
  transform: translateX(calc(-1 * var(--space-4)));
}

@media (width < 768px) {
  .hero {
    margin-inline: calc(-1 * var(--container-gutter));
    border-radius: 0;
    border-inline: 0;
  }

  .slide {
    grid-template-columns: 7rem 1fr;
    gap: var(--space-4);
    align-items: start;
    padding: var(--space-5) var(--container-gutter) var(--space-16);
    min-height: 0;
  }

  .title {
    font-size: var(--text-2xl);
  }

  .synopsis {
    font-size: var(--text-sm);
    -webkit-line-clamp: 4;
    line-clamp: 4;
  }

  .controls {
    left: var(--container-gutter);
    right: auto;
  }
}

/* phones: only the title sits beside the cover; the rest uses the whole width */
@media (width < 480px) {
  .slide {
    grid-template-columns: 6rem minmax(0, 1fr);
    grid-template-rows: auto 1fr;
    gap: 0 var(--space-4);
  }

  .info {
    display: contents;
  }

  .poster {
    grid-row: 1 / 3;
    margin-bottom: var(--space-4);
  }

  .eyebrow {
    align-self: end;
    margin-top: var(--space-4);
  }

  .genres,
  .synopsis,
  .actions {
    grid-column: 1 / -1;
  }

  .synopsis {
    margin-bottom: var(--space-4);
    font-size: var(--text-base);
    -webkit-line-clamp: 3;
    line-clamp: 3;
  }

  .actions > * {
    flex: 1 1 auto;
  }
}

@media (prefers-reduced-motion: reduce) {
  .slide-enter-active,
  .slide-leave-active {
    transition: none;
  }
}
</style>
