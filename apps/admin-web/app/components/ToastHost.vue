<script setup lang="ts">
const { toasts, dismiss } = useToast()
</script>

<template>
  <div
    class="toasts"
    role="status"
    aria-live="polite"
  >
    <div
      v-for="t in toasts"
      :key="t.id"
      class="toast"
      :class="t.kind"
      :role="t.kind === 'error' ? 'alert' : undefined"
    >
      <span>{{ t.text }}</span>
      <button
        class="btn-link close"
        aria-label="Fechar"
        @click="dismiss(t.id)"
      >
        ×
      </button>
    </div>
  </div>
</template>

<style scoped>
.toasts {
  position: fixed;
  right: 1rem;
  bottom: 1rem;
  z-index: var(--z-toast);
  display: grid;
  gap: 0.5rem;
  width: min(380px, calc(100vw - 2rem));
}

.toast {
  display: flex;
  justify-content: space-between;
  gap: 1rem;
  padding: 0.7rem 0.9rem;
  border-radius: var(--radius-md);
  background: var(--surface);
  border: 1px solid var(--border);
  border-left: 4px solid var(--ok);
  box-shadow: var(--shadow-lg);
}

.toast.error {
  border-left-color: var(--danger);
}

.close {
  font-size: 1.2rem;
  line-height: 1;
  color: var(--muted);
  cursor: pointer;
}
</style>
