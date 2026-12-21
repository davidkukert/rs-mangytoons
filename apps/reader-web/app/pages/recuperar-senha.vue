<script setup lang="ts">
import { MailCheck, Send } from 'lucide-vue-next'
import { REQUEST_RESET } from '~/graphql/operations'
import { emailProblem } from '~/utils/account'

useHead({ title: 'Recuperar senha — Mangytoons' })
const api = useApi()
const email = ref('')
const fieldError = ref<string | null>(null)
const sent = ref(false)
const failure = ref('')
const busy = ref(false)

async function submit() {
  failure.value = ''
  fieldError.value = emailProblem(email.value.trim())
  if (fieldError.value) {
    document.getElementById('email')?.focus()
    return
  }
  busy.value = true
  try {
    await api.request(REQUEST_RESET, { email: email.value.trim() }, { anonymous: true })
    sent.value = true
  }
  catch (e) {
    failure.value = errorMessage(e)
  }
  finally {
    busy.value = false
  }
}
</script>

<template>
  <AuthShell
    title="Recuperar senha"
    :subtitle="sent ? undefined : 'Informe o e-mail da conta e enviaremos um link para criar uma senha nova.'"
  >
    <div
      v-if="sent"
      class="sent"
      role="status"
    >
      <MailCheck
        :size="40"
        aria-hidden="true"
      />
      <p>
        Se existir uma conta com <strong>{{ email.trim() }}</strong>, enviamos um
        link para redefinir a senha. Ele vale por pouco tempo; confira também a
        caixa de spam.
      </p>
      <UiButton
        variant="secondary"
        @click="sent = false"
      >
        Usar outro e-mail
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
          id="email"
          label="E-mail da conta"
          :error="fieldError"
        >
          <UiInput
            v-model="email"
            aria-required="true"
            type="email"
            autocomplete="email"
            @input="fieldError = null"
          />
        </UiField>
        <UiButton
          type="submit"
          variant="primary"
          size="lg"
          block
          :icon="Send"
          :loading="busy"
        >
          Enviar link
        </UiButton>
      </form>
    </template>
    <template #footer>
      Lembrou a senha? <NuxtLink to="/entrar">
        Voltar para entrar
      </NuxtLink>
    </template>
  </AuthShell>
</template>

<style scoped>
.sent {
  display: grid;
  justify-items: start;
  gap: var(--space-3);
  color: var(--muted);
}

.sent svg {
  color: var(--ok);
}

.sent p {
  margin: 0;
}

.sent strong {
  color: var(--fg);
  overflow-wrap: anywhere;
}
</style>
