<script setup lang="ts">
import { CHANGE_PASSWORD, LOGOUT_ALL, PROFILE, REVOKE_SESSION, UPDATE_PROFILE } from '~/graphql/operations'
import type { ReadingStats, SessionInfo, User } from '~/graphql/types'
import { ApiError } from '#web-core/graphql'

definePageMeta({ middleware: 'auth' })
useHead({ title: 'Perfil — Mangytoons' })
const api = useApi()
const { user, clear } = useSession()

const profile = useAsync(() => api.request<{ mySessions: SessionInfo[], myReadingStats: ReadingStats }>(PROFILE))

// display name
const name = ref(user.value?.displayName ?? '')
const nameMsg = ref('')
const nameErr = ref<unknown>(null)
async function saveName() {
  nameMsg.value = ''
  nameErr.value = null
  try {
    const d = await api.request<{ updateProfile: User }>(UPDATE_PROFILE, { name: name.value.trim() })
    user.value = d.updateProfile
    nameMsg.value = 'Nome atualizado.'
  }
  catch (e) {
    nameErr.value = e
  }
}

// password
const pw = reactive({ current: '', next: '' })
const pwMsg = ref('')
const pwErr = ref<unknown>(null)
async function changePassword() {
  pwMsg.value = ''
  pwErr.value = null
  try {
    await api.request(CHANGE_PASSWORD, { current: pw.current, next: pw.next })
    pw.current = ''
    pw.next = ''
    pwMsg.value = 'Senha alterada. As outras sessões foram encerradas.'
    await profile.refresh()
  }
  catch (e) {
    pwErr.value = e
  }
}
const pwError = computed(() => {
  const e = pwErr.value
  if (e instanceof ApiError && e.fieldError('currentPassword')) return 'Senha atual incorreta.'
  if (e instanceof ApiError && e.fieldError('newPassword')) return 'A nova senha precisa ter ao menos 10 caracteres, com letras e números ou símbolos.'
  return e ? errorMessage(e) : ''
})

async function revoke(id: string) {
  await api.request(REVOKE_SESSION, { id })
  await profile.refresh()
}

async function logoutEverywhere() {
  if (!confirm('Encerrar a sessão em todos os dispositivos, inclusive este?')) return
  await api.request(LOGOUT_ALL)
  clear()
  await navigateTo('/entrar')
}

function device(ua: string | null): string {
  if (!ua) return 'Dispositivo desconhecido'
  const browser = /Edg\//.test(ua) ? 'Edge' : /Firefox\//.test(ua) ? 'Firefox' : /Chrome\//.test(ua) ? 'Chrome' : /Safari\//.test(ua) ? 'Safari' : 'Navegador'
  const os = /Windows/.test(ua) ? 'Windows' : /Android/.test(ua) ? 'Android' : /iPhone|iPad/.test(ua) ? 'iOS' : /Mac OS/.test(ua) ? 'macOS' : /Linux/.test(ua) ? 'Linux' : ''
  return os ? `${browser} · ${os}` : browser
}
</script>

<template>
  <div class="profile">
    <h1>Perfil</h1>
    <p class="muted">
      {{ user?.username }} · {{ user?.email }}
    </p>

    <section
      class="card"
      aria-labelledby="h-stats"
    >
      <h2 id="h-stats">
        Estatísticas de leitura
      </h2>
      <StateBlock
        :pending="profile.pending.value && !profile.data.value"
        :error="profile.error.value"
        @retry="profile.refresh"
      >
        <dl
          v-if="profile.data.value"
          class="stats"
        >
          <div><dt>Capítulos lidos</dt><dd>{{ profile.data.value.myReadingStats.chaptersCompleted }}</dd></div>
          <div><dt>Capítulos iniciados</dt><dd>{{ profile.data.value.myReadingStats.chaptersStarted }}</dd></div>
          <div><dt>Obras iniciadas</dt><dd>{{ profile.data.value.myReadingStats.worksStarted }}</dd></div>
          <div><dt>Páginas</dt><dd>{{ profile.data.value.myReadingStats.pagesRead }}</dd></div>
          <div><dt>Favoritos</dt><dd>{{ profile.data.value.myReadingStats.favorites }}</dd></div>
          <div><dt>Na biblioteca</dt><dd>{{ profile.data.value.myReadingStats.library.total }}</dd></div>
          <div><dt>Dias ativos (30 d)</dt><dd>{{ profile.data.value.myReadingStats.activeDaysLast30 }}</dd></div>
        </dl>
      </StateBlock>
    </section>

    <section
      class="card"
      aria-labelledby="h-nome"
    >
      <h2 id="h-nome">
        Nome de exibição
      </h2>
      <form
        class="row"
        @submit.prevent="saveName"
      >
        <label
          for="nome"
          class="sr-only"
        >Nome de exibição</label>
        <input
          id="nome"
          v-model="name"
          class="input grow"
          maxlength="64"
          required
        >
        <button
          class="btn"
          :disabled="!name.trim()"
        >
          Salvar
        </button>
      </form>
      <p
        v-if="nameMsg"
        class="hint"
        role="status"
      >
        {{ nameMsg }}
      </p>
      <p
        v-if="nameErr"
        class="field-error"
        role="alert"
      >
        {{ errorMessage(nameErr) }}
      </p>
    </section>

    <section
      class="card"
      aria-labelledby="h-senha"
    >
      <h2 id="h-senha">
        Alterar senha
      </h2>
      <form @submit.prevent="changePassword">
        <div class="field">
          <label for="atual">Senha atual</label>
          <input
            id="atual"
            v-model="pw.current"
            class="input"
            type="password"
            autocomplete="current-password"
            required
          >
        </div>
        <div class="field">
          <label for="nova">Nova senha</label>
          <input
            id="nova"
            v-model="pw.next"
            class="input"
            type="password"
            autocomplete="new-password"
            minlength="10"
            required
          >
        </div>
        <p
          v-if="pwError"
          class="field-error"
          role="alert"
        >
          {{ pwError }}
        </p>
        <p
          v-if="pwMsg"
          class="hint"
          role="status"
        >
          {{ pwMsg }}
        </p>
        <button
          class="btn"
          :disabled="!pw.current || !pw.next"
        >
          Alterar senha
        </button>
      </form>
    </section>

    <section
      class="card"
      aria-labelledby="h-sessoes"
    >
      <h2 id="h-sessoes">
        Sessões ativas
      </h2>
      <ul
        v-if="profile.data.value"
        class="sessions"
      >
        <li
          v-for="s in profile.data.value.mySessions"
          :key="s.id"
        >
          <div>
            <strong>{{ device(s.userAgent) }}</strong>
            <span
              v-if="s.current"
              class="chip"
            >Este dispositivo</span>
            <div class="muted small">
              Último uso {{ relativeTime(s.lastUsedAt) }}<span v-if="s.ip"> · {{ s.ip }}</span>
            </div>
          </div>
          <button
            v-if="!s.current"
            class="btn btn-sm"
            @click="revoke(s.id)"
          >
            Encerrar
          </button>
        </li>
      </ul>
      <button
        class="btn btn-sm"
        @click="logoutEverywhere"
      >
        Sair de todos os dispositivos
      </button>
    </section>
  </div>
</template>

<style scoped>
.profile {
  display: grid;
  gap: 1.25rem;
  max-width: 760px;
}

.profile h2 {
  margin-top: 0;
  font-size: 1.15rem;
}

.grow {
  flex: 1;
}

.stats {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
  gap: 0.75rem;
  margin: 0;
}

.stats div {
  background: var(--surface-2);
  border-radius: var(--radius-md);
  padding: 0.6rem 0.8rem;
}

.stats dt {
  font-size: 0.85rem;
  color: var(--muted);
}

.stats dd {
  margin: 0;
  font-size: 1.4rem;
  font-weight: 700;
}

.sessions {
  list-style: none;
  padding: 0;
  margin: 0 0 1rem;
}

.sessions li {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 1rem;
  padding: 0.6rem 0;
  border-bottom: 1px solid var(--border);
}

.small {
  font-size: 0.85rem;
}
</style>
