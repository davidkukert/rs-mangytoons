<script setup lang="ts">
const inApp = isApp()
</script>

<template>
  <!-- reads the new page title to screen readers after each navigation -->
  <NuxtRouteAnnouncer />
  <NuxtLayout>
    <NuxtPage />
  </NuxtLayout>
  <!-- here and not in the layout: the reading page has none -->
  <UiToastHost />
  <AppUpdate v-if="inApp" />
</template>
