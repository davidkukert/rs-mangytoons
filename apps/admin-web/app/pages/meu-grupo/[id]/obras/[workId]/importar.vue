<script setup lang="ts">
const { workId } = useRoute().params
const group = useMyGroup()
</script>

<template>
  <ChapterImport
    :work-id="String(workId)"
    :group="group"
  />
</template>
