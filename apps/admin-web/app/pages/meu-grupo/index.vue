<script setup lang="ts">
useHead({ title: 'Meu grupo — Mangytoons Admin' })
const { groups } = useSession()
if (groups.value.length === 1) await navigateTo(`/meu-grupo/${groups.value[0]!.group.id}`, { replace: true })
</script>

<template>
  <div>
    <h1>Meus grupos</h1>
    <ul>
      <li
        v-for="g in groups"
        :key="g.group.id"
      >
        <NuxtLink :to="`/meu-grupo/${g.group.id}`">
          {{ g.group.name }}
        </NuxtLink>
        <span class="muted"> · {{ g.role === 'LEADER' ? 'líder' : 'membro' }}</span>
      </li>
    </ul>
  </div>
</template>
