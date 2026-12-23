<script setup lang="ts">
import { ApiError } from '#web-core/graphql'

definePageMeta({ layout: 'blank' })
useHead({ title: 'Entrar — Mangytoons Admin' })
const { login, permissions, signedIn, away, recover } = useSession()
const route = useRoute()
const form = reactive({ login: '', password: '', code: '' })
/** the password is right; the account asks for the second step */
const asksCode = ref(false)
function back() {
  asksCode.value = false
  form.code = ''
  error.value = null
}
const error = ref<unknown>(null)
const busy = ref(false)

async function enter() {
  const next = typeof route.query.next === 'string' && route.query.next.startsWith('/') && !route.query.next.startsWith('//') ? route.query.next : null
  await navigateTo(next ?? homeFor(permissions.value))
}

/** Signed in already: only the server is missing. */
async function tryAgain() {
  if (busy.value) return
  busy.value = true
  error.value = null
  try {
    await recover()
    if (signedIn.value) await enter()
  }
  catch (e) {
    error.value = e
  }
  finally {
    busy.value = false
  }
}
useReturn(() => {
  if (away.value) void tryAgain()
})

async function submit() {
  busy.value = true
  error.value = null
  try {
    await login(form.login.trim(), form.password, form.code)
    await enter()
  }
  catch (e) {
    if (e instanceof ApiError && e.code === 'TWO_FACTOR_REQUIRED') {
      asksCode.value = true
      await nextTick()
      document.getElementById('codigo')?.focus()
    }
    else {
      error.value = e
    }
  }
  finally {
    busy.value = false
  }
}

const message = computed(() => {
  const e = error.value
  if (e instanceof ApiError && e.fieldError('code')) return 'Código incorreto ou já usado.'
  if (e instanceof ApiError && (e.code === 'UNAUTHENTICATED' || e.fieldError('login'))) return 'Credenciais inválidas.'
  return e ? errorMessage(e) : ''
})
</script>

<template>
  <section class="card login">
    <h1>Mangytoons admin</h1>
    <div
      v-if="away"
      class="away"
      role="alert"
    >
      <strong>O servidor não respondeu</strong>
      <p>Você continua conectado neste navegador. Assim que o servidor voltar, o painel abre onde você estava.</p>
      <button
        class="btn btn-primary"
        type="button"
        :disabled="busy"
        @click="tryAgain"
      >
        {{ busy ? 'Tentando…' : 'Tentar novamente' }}
      </button>
    </div>
    <div
      v-else-if="message"
      class="alert alert-error"
      role="alert"
    >
      {{ message }}
    </div>
    <form
      v-if="!away"
      @submit.prevent="submit"
    >
      <div
        v-if="asksCode"
        class="field"
      >
        <label for="codigo">Código do aplicativo autenticador</label>
        <input
          id="codigo"
          v-model="form.code"
          class="input"
          autocomplete="one-time-code"
          autocapitalize="characters"
          spellcheck="false"
          maxlength="32"
          aria-describedby="codigo-dica"
          required
        >
        <p
          id="codigo-dica"
          class="hint"
        >
          Sem o celular? Use um código de recuperação.
        </p>
      </div>
      <div
        v-if="!asksCode"
        class="field"
      >
        <label for="login">E-mail ou usuário</label>
        <input
          id="login"
          v-model="form.login"
          class="input"
          autocomplete="username"
          required
        >
      </div>
      <div
        v-if="!asksCode"
        class="field"
      >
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
        :disabled="busy || !form.login || !form.password || (asksCode && !form.code.trim())"
      >
        {{ busy ? 'Entrando…' : 'Entrar' }}
      </button>
      <button
        v-if="asksCode"
        class="btn btn-ghost"
        type="button"
        @click="back"
      >
        Voltar
      </button>
    </form>
  </section>
</template>

<style scoped>
.away {
  display: grid;
  gap: 0.75rem;
}

.login {
  width: min(380px, 100%);
}
</style>
