<script setup lang="ts">
import { Star } from 'lucide-vue-next'
import type { WorkCard } from '~/graphql/types'

/**
 * A work in lists.
 * - `poster` (grids and rails): cover with type and "new" badges, title, meta;
 * - `wide` ("continue reading"): small cover beside the title and progress;
 * - `compact` (list view, search): one dense row.
 *
 * The link holds the title (and a decorative cover), so its accessible name is
 * just the title; badges repeat what the meta line says and are hidden from
 * assistive technology.
 */
const props = withDefaults(defineProps<{
  work: WorkCard
  variant?: 'poster' | 'wide' | 'compact'
  /** replaces the default meta line (type, chapter, status) */
  subtitle?: string
  to?: string
  /** reading progress between 0 and 1 */
  progress?: number | null
  /** load the cover eagerly (above the fold) */
  eager?: boolean
}>(), { variant: 'poster', progress: null })

const href = computed(() => props.to ?? `/obras/${props.work.slug}`)
const typeLabel = computed(() => WORK_TYPE_LABEL[props.work.type] ?? props.work.type)
const statusLabel = computed(() => WORK_STATUS_LABEL[props.work.status] ?? '')
const isNew = computed(() => isRecent(props.work.latestChapter?.publishedAt))
const meta = computed(() => {
  if (props.subtitle) return props.subtitle
  const chapter = props.work.latestChapter ? `Cap. ${props.work.latestChapter.displayNumber}` : ''
  return props.variant === 'poster'
    ? [chapter, statusLabel.value].filter(Boolean).join(' · ')
    : [typeLabel.value, chapter, statusLabel.value].filter(Boolean).join(' · ')
})
const rating = computed(() => (props.subtitle || props.work.ratingAverage == null ? '' : formatRating(props.work.ratingAverage)))
/** what the meta line says, read once after the link */
const spoken = computed(() => [
  props.variant === 'poster' && !props.subtitle ? typeLabel.value : '',
  meta.value,
  rating.value ? `nota ${rating.value}` : '',
  isNew.value ? 'capítulo novo' : '',
  props.variant === 'compact' && props.work.latestChapter?.publishedAt ? `atualizada ${relativeTime(props.work.latestChapter.publishedAt)}` : '',
].filter(Boolean).join(' · '))
const percent = computed(() => (props.progress == null ? null : Math.round(props.progress * 100)))
</script>

<template>
  <article
    class="work-card"
    :class="variant"
  >
    <NuxtLink
      :to="href"
      class="link"
    >
      <div class="cover-wrap">
        <WorkCover
          :cover="work.cover"
          :title="work.title"
          :eager="eager"
          :sizes="variant === 'poster' ? '(max-width: 29.99rem) calc(50vw - 1.5rem), (max-width: 47.99rem) 45vw, 12rem' : '4rem'"
          decorative
        />
        <span
          v-if="variant === 'poster'"
          class="badges"
          aria-hidden="true"
        >
          <span class="badge type">{{ typeLabel }}</span>
          <span
            v-if="isNew"
            class="badge badge-solid"
          >Novo</span>
        </span>
      </div>
      <div class="body">
        <h3 class="title">
          {{ work.title }}
        </h3>
        <!-- shown here, read once below: the link's name stays just the title -->
        <span
          class="meta"
          aria-hidden="true"
        ><span
          v-if="rating"
          class="rating"
        ><Star
          :size="12"
          fill="currentColor"
        />{{ rating }}</span>{{ rating && meta ? ' · ' : '' }}{{ meta }}</span>
        <span
          v-if="variant === 'compact' && work.latestChapter?.publishedAt"
          class="meta when"
          aria-hidden="true"
        >
          Atualizada {{ relativeTime(work.latestChapter.publishedAt) }}
          <span
            v-if="isNew"
            class="badge badge-solid"
          >Novo</span>
        </span>
      </div>
    </NuxtLink>
    <p class="sr-only">
      {{ spoken }}
    </p>
    <div
      v-if="percent !== null"
      class="progress"
      role="progressbar"
      :aria-valuenow="percent"
      aria-valuemin="0"
      aria-valuemax="100"
      :aria-label="`Progresso em ${work.title}`"
    >
      <span
        class="bar"
        :style="{ width: `${percent}%` }"
      />
    </div>
  </article>
</template>

<style scoped>
.work-card {
  position: relative;
  min-width: 0;
}

.link {
  display: block;
  color: inherit;
  text-decoration: none;
  border-radius: var(--radius-md);
}

.link:focus-visible {
  outline: 2px solid var(--focus);
  outline-offset: 3px;
}

.cover-wrap {
  position: relative;
  border-radius: var(--radius-md);
  transition: transform var(--duration-base) var(--ease-out), box-shadow var(--duration-base) var(--ease-out);
}

.link:hover .cover-wrap,
.link:focus-visible .cover-wrap {
  transform: translateY(-3px);
  box-shadow: var(--shadow-md);
}

.badges {
  position: absolute;
  inset: var(--space-2) var(--space-2) auto;
  display: flex;
  justify-content: space-between;
  gap: var(--space-1);
  pointer-events: none;
}

.badge.type {
  --badge-bg: var(--surface);
  --badge-fg: var(--fg);

  box-shadow: var(--shadow-sm);
}

.body {
  display: block;
  min-width: 0;
}

.title {
  margin: var(--space-2) 0 var(--space-0-5);
  font-size: var(--text-sm);
  line-height: var(--leading-snug);
  overflow: hidden;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  line-clamp: 2;
  -webkit-box-orient: vertical;
  transition: color var(--duration-fast) var(--ease-out);
}

.meta {
  display: block;
  font-size: var(--text-xs);
  color: var(--muted);
}

.rating {
  color: var(--fg);
  font-weight: var(--weight-semibold);
}

.rating svg {
  margin-right: var(--space-0-5);
  vertical-align: -0.1em;
  color: var(--accent-text);
}

.progress {
  height: var(--space-1);
  margin-top: var(--space-2);
  border-radius: var(--radius-full);
  background: var(--surface-3);
  overflow: hidden;
}

.bar {
  display: block;
  height: 100%;
  background: var(--accent);
  border-radius: inherit;
}

/* ---- wide: "continue reading" ---- */
.wide {
  display: grid;
  grid-template-columns: 1fr;
  padding: var(--space-3);
  border-radius: var(--radius-lg);
  background: var(--surface);
  border: var(--border-width) solid var(--border);
}

.wide .link {
  display: grid;
  grid-template-columns: var(--space-16) 1fr;
  gap: var(--space-3);
  align-items: center;
}

.wide .link:hover .cover-wrap {
  transform: none;
  box-shadow: none;
}

.wide .title {
  margin-top: 0;
  font-size: var(--text-base);
}

.wide .meta {
  font-size: var(--text-sm);
}

/* ---- compact: list view ---- */
.compact .link {
  display: grid;
  grid-template-columns: var(--space-12) 1fr;
  gap: var(--space-4);
  align-items: center;
  padding: var(--space-2);
  border-radius: var(--radius-lg);
  transition: background var(--duration-fast) var(--ease-out);
}

.compact .link:hover {
  background: var(--surface-2);
}

.compact .link:hover .cover-wrap {
  transform: none;
  box-shadow: none;
}

.compact .title {
  margin-top: 0;
  font-size: var(--text-base);
}

.when {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  margin-top: var(--space-1);
}

.link:hover .title {
  color: var(--accent-text);
}

@media (prefers-reduced-motion: reduce) {
  .cover-wrap {
    transition: none;
  }

  .link:hover .cover-wrap,
  .link:focus-visible .cover-wrap {
    transform: none;
  }
}
</style>
