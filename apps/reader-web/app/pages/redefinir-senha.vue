<script setup lang="ts">
import { RESET_PASSWORD } from '~/graphql/operations'
import { ApiError } from '#web-core/graphql'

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
const done = ref(false)
const error = ref<unknown>(null)
const busy = ref(false)

const mismatch = computed(() => confirm.value.length > 0 && confirm.value !== password.value)

async function submit() {
  if (mismatch.value) return
  busy.value = true
  error.value = null
  try {
    await api.request(RESET_PASSWORD, { token: token.value, password: password.value }, { anonymous: true })
    done.value = true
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
  if (e instanceof ApiError && e.code === 'BAD_USER_INPUT' && e.fieldError('token')) return 'Link inválido ou expirado. Solicite um novo.'
  if (e instanceof ApiError && e.fieldError('newPassword')) return 'A senha precisa ter ao menos 10 caracteres, com letras e números ou símbolos.'
  return e ? errorMessage(e) : ''
})
</script>

<template>
  <section class="card auth-card">
    <h1>Redefinir senha</h1>
    <div
      v-if="done"
      class="alert alert-ok"
      role="status"
    >
      Senha alterada. <NuxtLink to="/entrar">Entre com a nova senha</NuxtLink>.
    </div>
    <div
      v-else-if="!token"
      class="alert alert-error"
    >
      Link inválido. <NuxtLink to="/recuperar-senha">Solicite um novo</NuxtLink>.
    </div>
    <form
      v-else
      @submit.prevent="submit"
    >
      <div
        v-if="message"
        class="alert alert-error"
        role="alert"
      >
        {{ message }}
      </div>
      <div class="field">
        <label for="nova">Nova senha</label>
        <input
          id="nova"
          v-model="password"
          class="input"
          type="password"
          autocomplete="new-password"
          minlength="10"
          required
        >
      </div>
      <div class="field">
        <label for="confirmar">Confirmar senha</label>
        <input
          id="confirmar"
          v-model="confirm"
          class="input"
          type="password"
          autocomplete="new-password"
          required
          :aria-invalid="mismatch"
          aria-describedby="confirmar-erro"
        >
        <span
          id="confirmar-erro"
          class="field-error"
        >{{ mismatch ? 'As senhas não conferem.' : '' }}</span>
      </div>
      <button
        class="btn btn-primary"
        :disabled="busy || !password || mismatch"
      >
        Salvar senha
      </button>
    </form>
  </section>
</template>
