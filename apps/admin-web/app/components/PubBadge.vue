<script setup lang="ts">
const props = defineProps<{ status: string, deleted?: boolean, chapter?: boolean, scheduledAt?: string | null }>()
const label = computed(() => (props.chapter ? CHAPTER_STATUS_LABEL : PUBLICATION_LABEL)[props.status] ?? props.status)
</script>

<template>
  <span
    v-if="deleted"
    class="badge danger"
  >Na lixeira</span>
  <span
    v-else-if="scheduledAt && status === 'DRAFT'"
    class="badge badge-accent"
  >Agendado para {{ formatDateTime(scheduledAt) }}</span>
  <span
    v-else
    class="badge"
    :class="{ ok: status === 'PUBLISHED', warn: status === 'DRAFT' }"
  >{{ label }}</span>
</template>
