<script setup lang="ts">
import type { Image } from '~/graphql/types'

/** Image of a translation group, or its first letter. Decorative: the name is next to it. */
defineProps<{ name: string, logo: Image | null, size?: 'sm' | 'lg' }>()
</script>

<template>
  <img
    v-if="logo"
    class="logo"
    :class="size"
    :src="logo.url"
    alt=""
    :width="logo.width"
    :height="logo.height"
    loading="lazy"
  >
  <UserAvatar
    v-else
    :name="name"
    :size="size"
  />
</template>

<style scoped>
.logo {
  flex: none;
  width: 3rem;
  height: 3rem;
  border-radius: var(--radius-md);
  object-fit: cover;
}

.logo.lg {
  width: 5rem;
  height: 5rem;
}
</style>
