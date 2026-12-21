<script setup lang="ts">
import { LogIn } from 'lucide-vue-next'
import { ApiError } from '#web-core/graphql'

useHead({ title: 'Entrar — Mangytoons' })
const { login } = useSession()
const route = useRoute()
const form = reactive({ login: '', password: '' })
const errors = reactive<{ login: string | null, password: string | null }>({ login: null, password: null })
const failure = ref('')
const busy = ref(false)

function nextPath(): string {
  const n = route.query.next
  // only same-site relative paths (prevents open redirects)
  return typeof n === 'string' && n.startsWith('/') && !n.startsWith('//') ? n : '/'
}

function validate(): boolean {
  errors.login = form.login.trim() ? null : 'Informe seu e-mail ou nome de usuário.'
  errors.password = form.password ? null : 'Informe a senha.'
  const first = errors.login ? 'login' : errors.password ? 'senha' : null
  if (first) document.getElementById(first)?.focus()
  return !first
}

async function submit() {
  failure.value = ''
  if (!validate()) return
  busy.value = true
  try {
    await login(form.login.trim(), form.password)
    await navigateTo(nextPath())
  }
  catch (e) {
    // the API answers wrong credentials without saying which part was wrong
    const wrong = e instanceof ApiError && (e.code === 'UNAUTHENTICATED' || !!e.fieldError('login'))
    failure.value = wrong ? 'E-mail/usuário ou senha incorretos.' : errorMessage(e)
  }
  finally {
    busy.value = false
  }
}
</script>

<template>
  <AuthShell
    title="Entrar"
    subtitle="Bom te ver de novo. Sua biblioteca e seu progresso estão te esperando."
  >
    <div
      v-if="failure"
      class="alert alert-error"
      role="alert"
    >
      {{ failure }}
    </div>
    <form
      class="auth-form"
      novalidate
      @submit.prevent="submit"
    >
      <UiField
        id="login"
        label="E-mail ou usuário"
        :error="errors.login"
      >
        <UiInput
          v-model="form.login"
          aria-required="true"
          autocomplete="username"
          autocapitalize="off"
          spellcheck="false"
          @input="errors.login = null"
        />
      </UiField>
      <UiField
        id="senha"
        label="Senha"
        :error="errors.password"
      >
        <PasswordInput
          v-model="form.password"
          aria-required="true"
          autocomplete="current-password"
          @input="errors.password = null"
        />
      </UiField>
      <NuxtLink
        class="forgot"
        to="/recuperar-senha"
      >
        Esqueci minha senha
      </NuxtLink>
      <UiButton
        type="submit"
        variant="primary"
        size="lg"
        block
        :icon="LogIn"
        :loading="busy"
      >
        Entrar
      </UiButton>
    </form>
    <template #footer>
      Ainda não tem conta? <NuxtLink to="/cadastro">
        Criar conta
      </NuxtLink>
    </template>
  </AuthShell>
</template>

<style scoped>
.forgot {
  justify-self: end;
  margin-top: calc(var(--space-2) * -1);
  font-size: var(--text-sm);
}
</style>
