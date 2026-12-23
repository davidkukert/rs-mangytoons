<script setup lang="ts">
import { SET_SUGGESTIONS, SUGGESTIONS_ON } from '~/graphql/operations'

/** Turns "Para você" on and off, for the account. */
const api = useApi()
const toast = useUiToast()
const state = useAsync(async () => (await api.request<{ me: { recommendationsEnabled: boolean } }>(SUGGESTIONS_ON)).me.recommendationsEnabled)
const saving = ref(false)

async function set(box: HTMLInputElement) {
  const enabled = box.checked
  saving.value = true
  try {
    await api.request(SET_SUGGESTIONS, { e: enabled })
    state.data.value = enabled
    toast.push({ title: enabled ? 'Sugestões ligadas' : 'Sugestões desligadas', tone: 'ok' })
  }
  catch (e) {
    box.checked = !enabled
    toast.push({ title: 'Não foi possível salvar', description: errorMessage(e), tone: 'danger' })
  }
  finally {
    saving.value = false
  }
}
</script>

<template>
  <StateBlock
    :pending="state.pending.value && state.data.value === null"
    :error="state.data.value === null ? state.error.value : null"
    @retry="state.refresh"
  >
    <label>
      <input
        type="checkbox"
        :checked="state.data.value === true"
        :disabled="saving"
        aria-describedby="sugestoes-dica"
        @change="set($event.target as HTMLInputElement)"
      > Mostrar “Para você” no início
    </label>
    <p
      id="sugestoes-dica"
      class="muted"
    >
      Compara os gêneros e as tags das obras que você leu, guardou ou favoritou, e diz o motivo de cada sugestão. Nunca é usada em anúncios.
    </p>
  </StateBlock>
</template>

<style scoped>
label {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-height: var(--control-h);
}

p {
  margin: 0;
  font-size: var(--text-sm);
}
</style>
