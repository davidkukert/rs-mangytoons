<script setup lang="ts">
const { pending, answer } = useConfirm()
const dialog = ref<HTMLDialogElement | null>(null)
const typed = ref('')

watch(pending, async (p) => {
  typed.value = ''
  await nextTick()
  if (p && !dialog.value?.open) dialog.value?.showModal()
  if (!p && dialog.value?.open) dialog.value.close()
})

const canConfirm = computed(() => !pending.value?.typeToConfirm || typed.value.trim() === pending.value.typeToConfirm)
</script>

<template>
  <dialog
    ref="dialog"
    class="dialog"
    aria-labelledby="confirm-title"
    @cancel.prevent="answer(false)"
  >
    <form
      v-if="pending"
      method="dialog"
      @submit.prevent="canConfirm && answer(true)"
    >
      <h2 id="confirm-title">
        {{ pending.title }}
      </h2>
      <p class="message">
        {{ pending.message }}
      </p>
      <div
        v-if="pending.typeToConfirm"
        class="field"
      >
        <label for="confirm-typed">Digite <strong>{{ pending.typeToConfirm }}</strong> para confirmar</label>
        <input
          id="confirm-typed"
          v-model="typed"
          class="input"
          autocomplete="off"
        >
      </div>
      <div class="row actions">
        <button
          type="button"
          class="btn"
          @click="answer(false)"
        >
          Cancelar
        </button>
        <button
          type="submit"
          class="btn"
          :class="pending.danger ? 'btn-danger solid' : 'btn-primary'"
          :disabled="!canConfirm"
        >
          {{ pending.confirmLabel ?? 'Confirmar' }}
        </button>
      </div>
    </form>
  </dialog>
</template>

<style scoped>
.dialog {
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  padding: 1.25rem 1.5rem;
  width: min(480px, 92vw);
  background: var(--surface);
  color: var(--fg);
}

.dialog::backdrop {
  background: var(--overlay);
}

h2 {
  margin-top: 0;
}

.message {
  white-space: pre-line;
}

.actions {
  justify-content: flex-end;
  margin-top: 1rem;
}
</style>
