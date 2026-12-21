<script setup lang="ts">
import { REQUEST_RESET } from '~/graphql/operations'

useHead({ title: 'Recuperar senha — Mangytoons' })
const api = useApi()
const email = ref('')
const sent = ref(false)
const error = ref<unknown>(null)
const busy = ref(false)

async function submit() {
  busy.value = true
  error.value = null
  try {
    await api.request(REQUEST_RESET, { email: email.value.trim() }, { anonymous: true })
    sent.value = true
  }
  catch (e) {
    error.value = e
  }
  finally {
    busy.value = false
  }
}
</script>

<template>
  <section class="card auth-card">
    <h1>Recuperar senha</h1>
    <div
      v-if="sent"
      class="alert alert-ok"
      role="status"
    >
      Se existir uma conta com esse e-mail, enviamos um link para redefinir a senha.
    </div>
    <template v-else>
      <div
        v-if="error"
        class="alert alert-error"
        role="alert"
      >
        {{ errorMessage(error) }}
      </div>
      <form @submit.prevent="submit">
        <div class="field">
          <label for="email">E-mail da conta</label>
          <input
            id="email"
            v-model="email"
            class="input"
            type="email"
            autocomplete="email"
            required
          >
        </div>
        <button
          class="btn btn-primary"
          :disabled="busy || !email"
        >
          Enviar link
        </button>
      </form>
    </template>
    <p><NuxtLink to="/entrar">Voltar para entrar</NuxtLink></p>
  </section>
</template>
