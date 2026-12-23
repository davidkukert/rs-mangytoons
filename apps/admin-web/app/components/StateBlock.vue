<script setup lang="ts">
const props = defineProps<{ pending?: boolean, error?: unknown, empty?: boolean, emptyText?: string }>()
const emit = defineEmits<{ retry: [] }>()
const unavailable = computed(() => ['NETWORK_ERROR', 'SERVICE_UNAVAILABLE', 'TIMEOUT'].includes((props.error as { code?: string } | null)?.code ?? ''))
</script>

<template>
  <div
    v-if="pending"
    class="state muted"
    role="status"
  >
    Carregando…
  </div>
  <div
    v-else-if="error"
    class="state"
    role="alert"
  >
    <strong>{{ unavailable ? 'API indisponível' : 'Não foi possível carregar' }}</strong>
    <p class="muted">
      {{ errorMessage(error) }}
    </p>
    <button
      class="btn btn-sm"
      @click="emit('retry')"
    >
      Tentar novamente
    </button>
  </div>
  <div
    v-else-if="empty"
    class="state muted"
  >
    {{ emptyText ?? 'Nenhum registro.' }}
  </div>
  <slot v-else />
</template>

<style scoped>
.state {
  padding: 2.5rem 1rem;
  text-align: center;
  display: grid;
  gap: 0.4rem;
  justify-items: center;
}
</style>
