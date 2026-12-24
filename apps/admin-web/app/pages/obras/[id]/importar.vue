<script setup lang="ts">
const { id } = useRoute().params
</script>

<template>
  <ChapterImport :work-id="String(id)" />
</template>
