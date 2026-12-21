<template>
  <main class="blank">
    <slot />
    <ToastHost />
  </main>
</template>

<style scoped>
.blank {
  min-height: 100vh;
  display: grid;
  place-items: center;
  padding: 1rem;
}
</style>
