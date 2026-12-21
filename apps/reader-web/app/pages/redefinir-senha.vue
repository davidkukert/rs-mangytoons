<script setup lang="ts">
import { CircleCheck, KeyRound } from 'lucide-vue-next'
import { RESET_PASSWORD } from '~/graphql/operations'
import { ApiError } from '#web-core/graphql'
import { passwordProblem } from '~/utils/account'

definePageMeta({ alias: ['/reset-password'] })
useHead({ title: 'Redefinir senha — Mangytoons' })
const api = useApi()
const route = useRoute()
// keep the one-time token out of the address bar/history once read
const token = ref(typeof route.query.token === 'string' ? route.query.token : '')
onMounted(() => {
  if (route.query.token) history.replaceState(history.state, '', '/redefinir-senha')
})
const password = ref('')
const confirm = ref('')
const errors = reactive<{ password: string | null, confirm: string | null }>({ password: null, confirm: null })
const done = ref(false)
const expired = ref(false)
const failure = ref('')
const busy = ref(false)

function confirmProblem(): string | null {
  if (!confirm.value) return 'Repita a nova senha.'
  return confirm.value === password.value ? null : 'As senhas não conferem.'
}

async function submit() {
  failure.value = ''
  errors.password = passwordProblem(password.value)
  errors.confirm = errors.password ? null : confirmProblem()
  const first = errors.password ? 'nova' : errors.confirm ? 'confirmar' : null
  if (first) {
    document.getElementById(first)?.focus()
    return
  }
  busy.value = true
  try {
    await api.request(RESET_PASSWORD, { token: token.value, password: password.value }, { anonymous: true })
    done.value = true
  }
  catch (e) {
    if (e instanceof ApiError && e.fieldError('token')) expired.value = true
    else if (e instanceof ApiError && e.fieldError('newPassword')) errors.password = passwordProblem(password.value) ?? 'Senha não aceita. Tente outra.'
    else failure.value = errorMessage(e)
  }
  finally {
    busy.value = false
  }
}
</script>

<template>
  <AuthShell
    title="Redefinir senha"
    :subtitle="done || expired || !token ? undefined : 'Escolha uma senha nova para a sua conta.'"
  >
    <div
      v-if="done"
      class="result"
      role="status"
    >
      <CircleCheck
        :size="40"
        class="ok"
        aria-hidden="true"
      />
      <p>Senha alterada. Por segurança, todas as sessões abertas foram encerradas.</p>
      <UiButton
        to="/entrar"
        variant="primary"
      >
        Entrar com a nova senha
      </UiButton>
    </div>
    <div
      v-else-if="expired || !token"
      class="result"
      role="alert"
    >
      <p>
        {{ expired ? 'Este link expirou ou já foi usado.' : 'Link inválido.' }}
        Peça um novo para continuar.
      </p>
      <UiButton
        to="/recuperar-senha"
        variant="primary"
      >
        Solicitar novo link
      </UiButton>
    </div>
    <template v-else>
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
          id="nova"
          label="Nova senha"
          :error="errors.password"
        >
          <PasswordInput
            v-model="password"
            aria-required="true"
            autocomplete="new-password"
            also-described-by="nova-forca"
            @input="errors.password = null"
          />
          <PasswordStrength
            id="nova-forca"
            :password="password"
          />
        </UiField>
        <UiField
          id="confirmar"
          label="Confirmar senha"
          :error="errors.confirm"
        >
          <PasswordInput
            v-model="confirm"
            aria-required="true"
            autocomplete="new-password"
            @input="errors.confirm = null"
          />
        </UiField>
        <UiButton
          type="submit"
          variant="primary"
          size="lg"
          block
          :icon="KeyRound"
          :loading="busy"
        >
          Salvar senha
        </UiButton>
      </form>
    </template>
  </AuthShell>
</template>

<style scoped>
.result {
  display: grid;
  justify-items: start;
  gap: var(--space-3);
}

.result p {
  margin: 0;
  color: var(--muted);
}

.ok {
  color: var(--ok);
}
</style>
