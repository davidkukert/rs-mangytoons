<script setup lang="ts">
const props = defineProps<{ status: string, deleted?: boolean, chapter?: boolean }>()
const label = computed(() => (props.chapter ? CHAPTER_STATUS_LABEL : PUBLICATION_LABEL)[props.status] ?? props.status)
</script>

<template>
  <span
    v-if="deleted"
    class="badge danger"
  >Na lixeira</span>
  <span
    v-else
    class="badge"
    :class="{ ok: status === 'PUBLISHED', warn: status === 'DRAFT' }"
  >{{ label }}</span>
</template>
