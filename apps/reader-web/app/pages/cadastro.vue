<script setup lang="ts">
import { UserPlus } from 'lucide-vue-next'
import { ApiError } from '#web-core/graphql'
import { emailProblem, passwordProblem, usernameProblem } from '~/utils/account'

useHead({ title: 'Criar conta — Mangytoons' })
const { register } = useSession()
const form = reactive({ email: '', username: '', displayName: '', password: '' })
type Field = 'email' | 'username' | 'password'
const errors = reactive<Record<Field, string | null>>({ email: null, username: null, password: null })
const failure = ref('')
const busy = ref(false)
/** field ids, in the order of the form (first invalid gets the focus) */
const IDS: Record<Field, string> = { email: 'email', username: 'usuario', password: 'senha' }

function check(f: Field): string | null {
  if (f === 'email') return emailProblem(form.email.trim())
  if (f === 'username') return usernameProblem(form.username.trim())
  return passwordProblem(form.password)
}

/** shows a field's problem when leaving it (only once something was typed) */
function touch(f: Field) {
  if (form[f]) errors[f] = check(f)
}

function focusFirstError(): boolean {
  const first = (Object.keys(IDS) as Field[]).find(f => errors[f])
  if (first) document.getElementById(IDS[first])?.focus()
  return !!first
}

async function submit() {
  failure.value = ''
  for (const f of Object.keys(IDS) as Field[]) errors[f] = check(f)
  if (focusFirstError()) return
  busy.value = true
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
    if (e instanceof ApiError && e.code === 'CONFLICT') {
      failure.value = 'Esse e-mail ou nome de usuário já está em uso. Já tem conta? Tente entrar.'
    }
    else if (e instanceof ApiError && e.code === 'BAD_USER_INPUT') {
      // the API agrees with the rules above; this covers anything it adds
      for (const f of Object.keys(IDS) as Field[]) {
        if (e.fieldError(f)) errors[f] = check(f) ?? 'Valor não aceito. Revise este campo.'
      }
      failure.value = 'Revise os campos destacados.'
      focusFirstError()
    }
    else {
      failure.value = errorMessage(e)
    }
  }
  finally {
    busy.value = false
  }
}
</script>

<template>
  <AuthShell
    title="Criar conta"
    subtitle="Salve obras na biblioteca, marque favoritas e continue a leitura em qualquer aparelho."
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
        id="email"
        label="E-mail"
        :error="errors.email"
      >
        <UiInput
          v-model="form.email"
          aria-required="true"
          type="email"
          autocomplete="email"
          @input="errors.email = null"
          @blur="touch('email')"
        />
      </UiField>
      <UiField
        id="usuario"
        label="Nome de usuário"
        hint="3 a 32 caracteres: letras sem acento, números, _, . ou -."
        :error="errors.username"
      >
        <UiInput
          v-model="form.username"
          aria-required="true"
          autocomplete="username"
          autocapitalize="off"
          spellcheck="false"
          maxlength="32"
          @input="errors.username = null"
          @blur="touch('username')"
        />
      </UiField>
      <UiField
        id="nome"
        label="Nome de exibição (opcional)"
        hint="Como você aparece no site. Se ficar vazio, usamos o nome de usuário."
      >
        <UiInput
          v-model="form.displayName"
          autocomplete="nickname"
          maxlength="64"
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
          autocomplete="new-password"
          also-described-by="senha-forca"
          @input="errors.password = null"
          @blur="touch('password')"
        />
        <PasswordStrength
          id="senha-forca"
          :password="form.password"
        />
      </UiField>
      <UiButton
        type="submit"
        variant="primary"
        size="lg"
        block
        :icon="UserPlus"
        :loading="busy"
      >
        Criar conta
      </UiButton>
      <p class="terms">
        Ao criar a conta você concorda com os
        <NuxtLink to="/termos">Termos de uso</NuxtLink> e a
        <NuxtLink to="/privacidade">Privacidade</NuxtLink>.
      </p>
    </form>
    <template #footer>
      Já tem conta? <NuxtLink to="/entrar">
        Entrar
      </NuxtLink>
    </template>
  </AuthShell>
</template>

<style scoped>
.terms {
  margin: 0;
  font-size: var(--text-sm);
  color: var(--muted);
  text-align: center;
}
</style>
