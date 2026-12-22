<script setup lang="ts">
import type { NotificationGroup } from '~/utils/notifications'

/** Notices; following one opens its chapter (the first unread one) or list. */
defineProps<{ groups: NotificationGroup[] }>()
const emit = defineEmits<{ follow: [group: NotificationGroup] }>()
</script>

<template>
  <ul class="notices">
    <li
      v-for="g in groups"
      :key="g.key"
    >
      <NuxtLink
        class="notice"
        :class="{ unread: g.unreadIds.length }"
        :to="g.to"
        @click="emit('follow', g)"
      >
        <WorkCover
          class="thumb"
          :cover="g.cover"
          :title="g.title"
          sizes="2.75rem"
          decorative
        />
        <span class="text">
          <strong>{{ g.title }}</strong>
          <span>{{ g.text }}</span>
          <time
            class="when"
            :datetime="g.createdAt"
            :title="new Date(g.createdAt).toLocaleString('pt-BR')"
          >{{ relativeTime(g.createdAt) }}</time>
        </span>
        <span
          v-if="g.unreadIds.length"
          class="dot"
        ><span class="sr-only">Não lida</span></span>
      </NuxtLink>
    </li>
  </ul>
</template>

<style scoped>
.notices {
  display: grid;
  margin: 0;
  padding: 0;
  list-style: none;
}

.notices li + li {
  border-top: var(--border-width) solid var(--border);
}

.notice {
  position: relative;
  display: grid;
  grid-template-columns: auto 1fr auto;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-3) var(--space-4);
  color: inherit;
  text-decoration: none;
}

.notice:hover {
  background: var(--surface-2);
}

.notice:focus-visible {
  outline-offset: -3px;
}

.thumb {
  width: 2.75rem;
  border-radius: var(--radius-xs);
}

.text {
  display: grid;
  min-width: 0;
  line-height: var(--leading-snug);
}

.text > * {
  display: -webkit-box;
  overflow: hidden;
  overflow-wrap: anywhere;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 3;
}

.text strong {
  font-weight: var(--weight-medium);
}

.unread .text strong {
  font-weight: var(--weight-bold);
}

.when {
  color: var(--muted);
  font-size: var(--text-sm);
}

.dot {
  width: var(--space-2);
  height: var(--space-2);
  border-radius: var(--radius-full);
  background: var(--accent);
}
</style>
