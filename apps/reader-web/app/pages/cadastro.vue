<script setup lang="ts">
import { ApiError } from '#web-core/graphql'

useHead({ title: 'Criar conta — Mangytoons' })
const { register } = useSession()
const form = reactive({ email: '', username: '', displayName: '', password: '' })
const error = ref<unknown>(null)
const busy = ref(false)

const fieldError = (f: string) => (error.value instanceof ApiError ? error.value.fieldError(f) : undefined)

async function submit() {
  busy.value = true
  error.value = null
  try {
    await register({
      email: form.email.trim(),
      username: form.username.trim(),
      displayName: form.displayName.trim() || undefined,
      password: form.password,
    })
    await navigateTo('/')
  }
  catch (e) {
    error.value = e
  }
  finally {
    busy.value = false
  }
}

const generic = computed(() => {
  const e = error.value
  if (!e) return ''
  if (e instanceof ApiError && e.code === 'CONFLICT') return 'E-mail ou nome de usuário já em uso.'
  if (e instanceof ApiError && e.code === 'BAD_USER_INPUT') return 'Revise os campos destacados.'
  return errorMessage(e)
})
</script>

<template>
  <section class="card auth-card">
    <h1>Criar conta</h1>
    <div
      v-if="generic"
      class="alert alert-error"
      role="alert"
    >
      {{ generic }}
    </div>
    <form
      novalidate
      @submit.prevent="submit"
    >
      <div class="field">
        <label for="email">E-mail</label>
        <input
          id="email"
          v-model="form.email"
          class="input"
          type="email"
          autocomplete="email"
          required
          :aria-invalid="!!fieldError('email')"
          aria-describedby="email-erro"
        >
        <span
          id="email-erro"
          class="field-error"
        >{{ fieldError('email') }}</span>
      </div>
      <div class="field">
        <label for="usuario">Nome de usuário</label>
        <input
          id="usuario"
          v-model="form.username"
          class="input"
          autocomplete="username"
          minlength="3"
          maxlength="32"
          required
          :aria-invalid="!!fieldError('username')"
          aria-describedby="usuario-dica usuario-erro"
        >
        <span
          id="usuario-dica"
          class="hint"
        >3 a 32 caracteres: letras, números, _ ou -.</span>
        <span
          id="usuario-erro"
          class="field-error"
        >{{ fieldError('username') }}</span>
      </div>
      <div class="field">
        <label for="nome">Nome de exibição (opcional)</label>
        <input
          id="nome"
          v-model="form.displayName"
          class="input"
          autocomplete="nickname"
          maxlength="64"
        >
      </div>
      <div class="field">
        <label for="senha">Senha</label>
        <input
          id="senha"
          v-model="form.password"
          class="input"
          type="password"
          autocomplete="new-password"
          minlength="10"
          required
          :aria-invalid="!!fieldError('password')"
          aria-describedby="senha-dica senha-erro"
        >
        <span
          id="senha-dica"
          class="hint"
        >Mínimo de 10 caracteres, com letras e números ou símbolos.</span>
        <span
          id="senha-erro"
          class="field-error"
        >{{ fieldError('password') }}</span>
      </div>
      <button
        class="btn btn-primary"
        type="submit"
        :disabled="busy"
      >
        {{ busy ? 'Criando…' : 'Criar conta' }}
      </button>
    </form>
    <p>Já tem conta? <NuxtLink to="/entrar">Entrar</NuxtLink></p>
  </section>
</template>
