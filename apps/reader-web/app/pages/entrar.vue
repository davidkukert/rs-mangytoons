<script setup lang="ts">
import { ApiError } from '#web-core/graphql'

useHead({ title: 'Entrar — Mangytoons' })
const { login } = useSession()
const route = useRoute()
const form = reactive({ login: '', password: '' })
const error = ref<unknown>(null)
const busy = ref(false)

function nextPath(): string {
  const n = route.query.next
  // only same-site relative paths (prevents open redirects)
  return typeof n === 'string' && n.startsWith('/') && !n.startsWith('//') ? n : '/'
}

async function submit() {
  busy.value = true
  error.value = null
  try {
    await login(form.login.trim(), form.password)
    await navigateTo(nextPath())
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
  if (e instanceof ApiError && e.code === 'UNAUTHENTICATED') return 'E-mail/usuário ou senha incorretos.'
  return e ? errorMessage(e) : ''
})
</script>

<template>
  <section class="card auth-card">
    <h1>Entrar</h1>
    <div
      v-if="message"
      class="alert alert-error"
      role="alert"
    >
      {{ message }}
    </div>
    <form
      novalidate
      @submit.prevent="submit"
    >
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
        type="submit"
        :disabled="busy || !form.login || !form.password"
      >
        {{ busy ? 'Entrando…' : 'Entrar' }}
      </button>
    </form>
    <p class="row">
      <NuxtLink to="/recuperar-senha">Esqueci minha senha</NuxtLink>
      <span aria-hidden="true">·</span>
      <NuxtLink to="/cadastro">Criar conta</NuxtLink>
    </p>
  </section>
</template>
