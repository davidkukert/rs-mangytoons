<script setup lang="ts">
import { ApiError } from '#web-core/graphql'

definePageMeta({ layout: 'blank' })
useHead({ title: 'Entrar — Mangytoons Admin' })
const { login, permissions } = useSession()
const route = useRoute()
const form = reactive({ login: '', password: '' })
const error = ref<unknown>(null)
const busy = ref(false)

async function submit() {
  busy.value = true
  error.value = null
  try {
    await login(form.login.trim(), form.password)
    const next = typeof route.query.next === 'string' && route.query.next.startsWith('/') && !route.query.next.startsWith('//') ? route.query.next : null
    await navigateTo(next ?? homeFor(permissions.value))
  }
  catch (e) {
    error.value = e
  }
  finally {
    busy.value = false
  }
}

const message = computed(() => {
  const e = error.value
  if (e instanceof ApiError && e.code === 'UNAUTHENTICATED') return 'Credenciais inválidas.'
  return e ? errorMessage(e) : ''
})
</script>

<template>
  <section class="card login">
    <h1>Mangytoons admin</h1>
    <div
      v-if="message"
      class="alert alert-error"
      role="alert"
    >
      {{ message }}
    </div>
    <form @submit.prevent="submit">
      <div class="field">
        <label for="login">E-mail ou usuário</label>
        <input
          id="login"
          v-model="form.login"
          class="input"
          autocomplete="username"
          required
        >
      </div>
      <div class="field">
        <label for="senha">Senha</label>
        <input
          id="senha"
          v-model="form.password"
          class="input"
          type="password"
          autocomplete="current-password"
          required
        >
      </div>
      <button
        class="btn btn-primary"
        :disabled="busy || !form.login || !form.password"
      >
        {{ busy ? 'Entrando…' : 'Entrar' }}
      </button>
    </form>
  </section>
</template>

<style scoped>
.login {
  width: min(380px, 100%);
}
</style>
