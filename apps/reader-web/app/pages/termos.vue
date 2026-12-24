<script setup lang="ts">
// privacy used to be a part of this page: old links still arrive here
definePageMeta({
  middleware: to => ['#privacidade', '#anuncios'].includes(to.hash)
    ? navigateTo({ path: '/privacidade', hash: to.hash === '#anuncios' ? to.hash : '' }, { replace: true })
    : undefined,
})
</script>

<template>
  <SitePage
    page="TERMS"
    title="Termos de uso"
    dated
  />
</template>
