<script setup lang="ts">
const props = defineProps<{ status: string, deleted?: boolean, chapter?: boolean, scheduledAt?: string | null, offAir?: boolean, review?: 'WAITING' | 'APPROVED' | 'RETURNED' | null }>()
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
    v-else-if="review === 'WAITING' && status === 'DRAFT'"
    class="badge badge-accent"
  >Em revisão</span>
  <span
    v-else-if="review === 'RETURNED' && status === 'DRAFT'"
    class="badge danger"
  >Devolvido</span>
  <span
    v-else-if="offAir && status === 'PUBLISHED'"
    class="badge warn"
    title="Obras adultas estão desativadas no site"
  >Fora do ar</span>
  <span
    v-else
    class="badge"
    :class="{ ok: status === 'PUBLISHED', warn: status === 'DRAFT' }"
  >{{ label }}</span>
</template>
