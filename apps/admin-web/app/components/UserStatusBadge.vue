<script setup lang="ts">
defineProps<{ status: string }>()
</script>

<template>
  <span
    class="badge"
    :class="status === 'ACTIVE' ? 'ok' : 'danger'"
  >{{ USER_STATUS_LABEL[status] ?? status }}</span>
</template>
