<script setup lang="ts">
const { id, chapterId } = useRoute().params
</script>

<template>
  <ChapterEditor
    :work-id="String(id)"
    :chapter-id="String(chapterId)"
  />
</template>
