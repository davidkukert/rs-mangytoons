<script setup lang="ts">
/** Loading, empty, error and unavailable states with a retry action. */
const props = defineProps<{
  pending?: boolean
  error?: unknown
  empty?: boolean
  emptyText?: string
}>()
const emit = defineEmits<{ retry: [] }>()

const { items: offline } = useDownloads()
const unavailable = computed(() => {
  const code = (props.error as { code?: string } | null)?.code
  return code === 'NETWORK_ERROR' || code === 'SERVICE_UNAVAILABLE' || code === 'TIMEOUT'
})
</script>

<template>
  <div
    v-if="pending"
    class="state"
    role="status"
    aria-live="polite"
  >
    <span
      class="spinner"
      aria-hidden="true"
    />
    <span>Carregando…</span>
  </div>
  <div
    v-else-if="error"
    class="state"
    role="alert"
  >
    <strong>{{ unavailable ? 'Serviço indisponível' : 'Não foi possível carregar' }}</strong>
    <p class="muted">
      {{ errorMessage(error) }}
    </p>
    <button
      class="btn btn-sm"
      @click="emit('retry')"
    >
      Tentar novamente
    </button>
    <NuxtLink
      v-if="unavailable && offline.length"
      class="btn btn-sm"
      to="/downloads"
    >Ler o que baixei</NuxtLink>
  </div>
  <div
    v-else-if="empty"
    class="state muted"
  >
    <slot name="empty">
      {{ emptyText ?? 'Nada por aqui ainda.' }}
    </slot>
  </div>
  <slot v-else />
</template>

<style scoped>
.state {
  display: grid;
  justify-items: center;
  gap: 0.5rem;
  padding: 3rem 1rem;
  text-align: center;
}

.spinner {
  width: 2rem;
  height: 2rem;
  border: 3px solid var(--border);
  border-top-color: var(--accent);
  border-radius: var(--radius-full);
  animation: spin 0.8s linear infinite;
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}
</style>
