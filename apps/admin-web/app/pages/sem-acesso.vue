<script setup lang="ts">
useHead({ title: 'Sem acesso — Mangytoons Admin' })
const { permissions } = useSession()
const home = computed(() => homeFor(permissions.value))
</script>

<template>
  <section class="card">
    <h1>Sem acesso</h1>
    <p>Sua conta não tem permissão para esta seção.</p>
    <NuxtLink
      v-if="home !== '/sem-acesso'"
      class="btn"
      :to="home"
    >
      Ir para uma seção permitida
    </NuxtLink>
  </section>
</template>
