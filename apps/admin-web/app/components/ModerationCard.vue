<script setup lang="ts">
import { COMMENT_REASON_LABEL, type ModeratedAuthor } from '~/utils/comments'

/** Something a reader wrote, why it needs a decision and the actions for it. */
defineProps<{
  author: ModeratedAuthor | null
  meta: string
  /** names the group of actions */
  label: string
  words: string[]
  reports: { reason: string, count: number }[]
  /** other reasons to show */
  notes?: string[]
}>()
const emit = defineEmits<{ suspend: [author: ModeratedAuthor] }>()
const { can } = useSession()
</script>

<template>
  <li class="card">
    <div>
      <p class="who">
        <strong>{{ author?.displayName ?? 'Conta removida' }}</strong>
        <NuxtLink
          v-if="author && can('users.read')"
          :to="`/usuarios/${author.id}`"
        >
          @{{ author.username }}
        </NuxtLink>
        <span
          v-else-if="author"
          class="muted"
        >@{{ author.username }}</span>
        <span
          v-if="author?.suspended"
          class="badge"
        >Suspensa de comentar</span>
      </p>
      <p class="muted">
        {{ meta }}
      </p>
    </div>
    <slot />
    <ul
      v-if="words.length || reports.length || notes?.length"
      class="tags"
      aria-label="Motivos"
    >
      <li v-if="words.length">
        Palavra proibida: {{ words.join(', ') }}
      </li>
      <li
        v-for="r in reports"
        :key="r.reason"
      >
        {{ COMMENT_REASON_LABEL[r.reason] ?? r.reason }}: {{ r.count === 1 ? '1 denúncia' : `${r.count} denúncias` }}
      </li>
      <li
        v-for="n in notes"
        :key="n"
      >
        {{ n }}
      </li>
    </ul>
    <div
      class="buttons"
      role="group"
      :aria-label="label"
    >
      <slot name="actions" />
      <UiButton
        v-if="author && !author.suspended"
        variant="ghost"
        size="sm"
        @click="emit('suspend', author)"
      >
        Suspender pessoa
      </UiButton>
    </div>
  </li>
</template>

<style scoped>
.card {
  display: grid;
  gap: var(--space-3);
}

.card p {
  margin: 0;
}

.muted {
  font-size: var(--text-sm);
}

.who {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0 var(--space-2);
}

.tags {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1) var(--space-4);
  margin: 0;
  padding: 0;
  color: var(--muted);
  font-size: var(--text-sm);
  list-style: none;
}

.buttons {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}
</style>
