<script setup lang="ts">
import type { WorkCard } from '~/graphql/types'

defineProps<{ work: WorkCard, subtitle?: string, to?: string }>()
</script>

<template>
  <article class="work-card">
    <NuxtLink
      :to="to ?? `/obras/${work.slug}`"
      class="link"
    >
      <WorkCover
        :cover="work.cover"
        :title="work.title"
      />
      <h3 class="title">{{ work.title }}</h3>
    </NuxtLink>
    <p class="meta muted">
      <template v-if="subtitle">
        {{ subtitle }}
      </template>
      <template v-else>
        {{ WORK_TYPE_LABEL[work.type] ?? work.type }}
        <span v-if="work.latestChapter"> · Cap. {{ work.latestChapter.displayNumber }}</span>
      </template>
    </p>
  </article>
</template>

<style scoped>
.work-card {
  min-width: 0;
}

.link {
  text-decoration: none;
  display: block;
}

.link:hover .title {
  color: var(--accent);
}

.title {
  font-size: 0.98rem;
  margin: 0.5rem 0 0.1rem;
  overflow: hidden;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  line-clamp: 2;
  -webkit-box-orient: vertical;
}

.meta {
  margin: 0;
  font-size: 0.85rem;
}
</style>
