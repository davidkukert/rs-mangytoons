<script setup lang="ts">
import { LogIn, ShieldCheck } from 'lucide-vue-next'
import { ApiError } from '#web-core/graphql'

useHead({ title: 'Entrar — Mangytoons' })
const { login } = useSession()
const route = useRoute()
const form = reactive({ login: '', password: '', code: '' })
const errors = reactive<{ login: string | null, password: string | null, code: string | null }>({ login: null, password: null, code: null })
/** the password is right; the account asks for the second step */
const asksCode = ref(false)
function back() {
  asksCode.value = false
  form.code = ''
  errors.code = null
}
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
  errors.code = asksCode.value && !form.code.trim() ? 'Informe o código.' : null
  const first = errors.login ? 'login' : errors.password ? 'senha' : errors.code ? 'codigo' : null
  if (first) document.getElementById(first)?.focus()
  return !first
}

async function submit() {
  failure.value = ''
  if (!validate()) return
  busy.value = true
  try {
    await login(form.login.trim(), form.password, form.code)
    await navigateTo(nextPath())
  }
  catch (e) {
    if (e instanceof ApiError && (e.code === 'TWO_FACTOR_REQUIRED' || e.fieldError('code'))) {
      asksCode.value = true
      errors.code = e.fieldError('code') ? 'Código incorreto ou já usado.' : null
      await nextTick()
      document.getElementById('codigo')?.focus()
      return
    }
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
    :title="asksCode ? 'Verificação em duas etapas' : 'Entrar'"
    :subtitle="asksCode ? 'Falta só o código que o seu aplicativo autenticador mostra agora.' : 'Bom te ver de novo. Sua biblioteca e seu progresso estão te esperando.'"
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
      <template v-if="asksCode">
        <UiField
          id="codigo"
          label="Código"
          hint="Sem o celular? Use um dos seus códigos de recuperação."
          :error="errors.code"
        >
          <UiInput
            v-model="form.code"
            aria-required="true"
            autocomplete="one-time-code"
            autocapitalize="characters"
            spellcheck="false"
            maxlength="32"
            @input="errors.code = null"
          />
        </UiField>
        <UiButton
          type="submit"
          variant="primary"
          size="lg"
          block
          :icon="ShieldCheck"
          :loading="busy"
        >
          Confirmar
        </UiButton>
        <UiButton
          variant="ghost"
          block
          @click="back"
        >
          Voltar
        </UiButton>
      </template>
      <UiField
        v-if="!asksCode"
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
        v-if="!asksCode"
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
        v-if="!asksCode"
        class="forgot"
        to="/recuperar-senha"
      >
        Esqueci minha senha
      </NuxtLink>
      <UiButton
        v-if="!asksCode"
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
