<script setup lang="ts">
const config = useRuntimeConfig()
const healthUrl = `${apiBaseUrl(config.public.apiUrl)}/health`
const { data, error } = await useFetch<{ status: string, version: string }>(healthUrl, { server: false })
</script>

<template>
  <main style="padding: 2rem">
    <h1>Mangytoons Admin</h1>
    <p v-if="data">
      API: {{ data.status }} (v{{ data.version }})
    </p>
    <p v-else-if="error">
      API indisponível
    </p>
    <p v-else>
      Verificando API…
    </p>
  </main>
</template>
