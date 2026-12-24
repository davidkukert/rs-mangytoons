<script setup lang="ts">
const { workId, chapterId } = useRoute().params
const group = useMyGroup()
</script>

<template>
  <ChapterEditor
    :work-id="String(workId)"
    :chapter-id="String(chapterId)"
    :group="group"
  />
</template>
