<script setup lang="ts">
/** The operator's own safety. The only page that opens while the panel waits for the second step. */
useHead({ title: 'Minha conta — Mangytoons Admin' })
const api = useApi()
const { user, reload } = useSession()
const state = useAsync(async () => (await api.request<{ myTwoFactor: TwoFactorStatus }>(MY_TWO_FACTOR)).myTwoFactor)
async function changed() {
  await Promise.all([state.refresh(), reload()])
}
</script>

<template>
  <div class="account">
    <h1>Minha conta</h1>
    <p
      v-if="user?.needsTwoFactor"
      class="alert alert-warn"
      role="status"
    >
      O painel agora só abre com a verificação em duas etapas. Ligue-a abaixo para continuar.
    </p>
    <section
      class="card"
      aria-labelledby="h-duas"
    >
      <h2 id="h-duas">
        Verificação em duas etapas
      </h2>
      <StateBlock
        :pending="state.pending.value && !state.data.value"
        :error="state.data.value ? null : state.error.value"
        @retry="state.refresh"
      >
        <UiTwoFactor
          v-if="state.data.value?.available"
          :status="state.data.value"
          :request="api.request"
          :describe-error="errorMessage"
          @changed="changed"
        />
        <p v-else>
          Ainda não está disponível: falta configurar <code>TWO_FACTOR_KEY</code> no servidor.
        </p>
      </StateBlock>
    </section>
  </div>
</template>

<style scoped>
.account {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-4);
  max-width: 44rem;
}

h1,
h2,
p {
  margin: 0;
}

.card {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-4);
}
</style>
