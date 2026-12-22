<script setup lang="ts">
import type { CommentPlace, CommentSpace } from '~/graphql/types'

/** The comments of a chapter, loaded when opened. */
const open = defineModel<boolean>('open', { default: false })
defineProps<{ place: CommentPlace, space: CommentSpace, first?: string | null }>()
const emit = defineEmits<{ count: [number] }>()
</script>

<template>
  <UiDrawer
    v-model:open="open"
    :title="space.count ? `Comentários (${space.count})` : 'Comentários'"
  >
    <CommentsPanel
      :place="place"
      :space="space"
      :first="first"
      @count="emit('count', $event)"
    />
  </UiDrawer>
</template>
