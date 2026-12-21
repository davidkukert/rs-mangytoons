<script setup lang="ts">
/**
 * How readers will see the work while it is edited: the catalog card and the
 * top of the work page. Follows the form as it changes; not interactive.
 */
const props = defineProps<{
  title: string
  synopsis: string
  type: string
  status: string
  contentRating: string
  readingDirection: string
  releaseYear: string
  genres: string[]
  cover: string | null
}>()
const name = computed(() => props.title.trim() || 'Título da obra')
const year = computed(() => props.releaseYear.trim())
</script>

<template>
  <section
    class="work-preview"
    aria-labelledby="pv-title"
  >
    <h2 id="pv-title">
      Como o leitor verá
    </h2>

    <p class="pv-label">
      Cartão no catálogo
    </p>
    <div
      class="pv-card"
      aria-hidden="true"
    >
      <div class="pv-cover">
        <img
          v-if="cover"
          :src="cover"
          alt=""
        >
        <span class="pv-type">{{ WORK_TYPE_LABEL[type] ?? type }}</span>
      </div>
      <strong class="pv-card-title">{{ name }}</strong>
      <span class="pv-muted">{{ WORK_STATUS_LABEL[status] ?? status }}</span>
    </div>

    <p class="pv-label">
      Topo da página da obra
    </p>
    <div
      class="pv-head"
      aria-hidden="true"
    >
      <div
        class="pv-banner"
        :style="cover ? { backgroundImage: `url(${JSON.stringify(cover)})` } : undefined"
      />
      <div class="pv-head-body">
        <div class="pv-cover small">
          <img
            v-if="cover"
            :src="cover"
            alt=""
          >
        </div>
        <div class="pv-head-text">
          <strong class="pv-head-title">{{ name }}</strong>
          <div class="pv-badges">
            <span>{{ WORK_TYPE_LABEL[type] ?? type }}</span>
            <span>{{ WORK_STATUS_LABEL[status] ?? status }}</span>
            <span v-if="year">{{ year }}</span>
            <span>{{ RATING_LABEL[contentRating] ?? contentRating }}</span>
          </div>
        </div>
      </div>
      <p class="pv-synopsis">
        {{ synopsis.trim() || 'A sinopse aparece aqui.' }}
      </p>
      <p
        v-if="genres.length"
        class="pv-genres"
      >
        <span
          v-for="g in genres"
          :key="g"
        >{{ g }}</span>
      </p>
      <p class="pv-muted">
        Leitura: {{ DIRECTION_LABEL[readingDirection] ?? readingDirection }}
      </p>
    </div>
  </section>
</template>

<style scoped>
.work-preview {
  display: grid;
  gap: var(--space-2);
}

.work-preview h2 {
  margin: 0;
  font-size: var(--text-base);
}

.pv-label {
  margin: var(--space-2) 0 0;
  color: var(--muted);
  font-size: var(--text-xs);
  font-weight: var(--weight-semibold);
  letter-spacing: var(--tracking-wide);
  text-transform: uppercase;
}

.pv-card {
  display: grid;
  gap: var(--space-1);
  width: 9rem;
}

.pv-cover {
  position: relative;
  aspect-ratio: 2 / 3;
  overflow: hidden;
  border-radius: var(--radius-md);
  background: var(--surface-3);
  box-shadow: var(--shadow-sm);
}

.pv-cover img {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.pv-cover.small {
  flex: none;
  width: 4.5rem;
}

.pv-type {
  position: absolute;
  top: var(--space-1-5);
  left: var(--space-1-5);
  padding: 0 var(--space-1-5);
  border-radius: var(--radius-xs);
  background: var(--accent);
  color: var(--accent-fg);
  font-size: var(--text-2xs);
  font-weight: var(--weight-bold);
  text-transform: uppercase;
}

.pv-card-title {
  display: -webkit-box;
  overflow: hidden;
  font-size: var(--text-sm);
  line-height: var(--leading-snug);
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
}

.pv-muted {
  margin: 0;
  color: var(--muted);
  font-size: var(--text-xs);
}

.pv-head {
  position: relative;
  display: grid;
  gap: var(--space-2);
  padding: var(--space-3);
  overflow: hidden;
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface);
}

.pv-banner {
  position: absolute;
  inset: 0 0 auto;
  height: 5rem;
  background-color: var(--surface-3);
  background-position: center;
  background-size: cover;
  filter: blur(16px) saturate(1.2);
  opacity: 0.6;
}

.pv-head-body {
  position: relative;
  display: flex;
  align-items: flex-end;
  gap: var(--space-3);
  padding-top: var(--space-6);
}

.pv-head-title {
  display: block;
  font-family: var(--font-display);
  font-size: var(--text-lg);
  line-height: var(--leading-tight);
}

.pv-badges,
.pv-genres {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1);
  margin: var(--space-1) 0 0;
}

.pv-badges span,
.pv-genres span {
  padding: 0 var(--space-1-5);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-full);
  color: var(--muted);
  font-size: var(--text-2xs);
}

.pv-synopsis {
  display: -webkit-box;
  margin: 0;
  overflow: hidden;
  font-size: var(--text-sm);
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 3;
}
</style>
