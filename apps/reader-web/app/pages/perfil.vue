<script setup lang="ts">
import { LogOut, Monitor, Smartphone } from 'lucide-vue-next'
import { CHANGE_PASSWORD, LOGOUT_ALL, MY_PROFILE, PROFILE, REVOKE_SESSION, UPDATE_PROFILE } from '~/graphql/operations'
import type { MyProfile, ReadingStats, SessionInfo, User } from '~/graphql/types'
import { ApiError } from '#web-core/graphql'
import { deviceName, isMobileDevice, passwordProblem } from '~/utils/account'
import type { ReaderAppearance, ReaderMode } from '~/utils/reader'

definePageMeta({ middleware: 'auth' })
useHead({ title: 'Perfil — Mangytoons' })
const ads = useAdNetwork()
const api = useApi()
const toast = useUiToast()
const { user, clear } = useSession()
const { preference, preferences, set: setTheme } = useTheme()
const settings = useReaderSettings()

const profile = useAsync(() => api.request<{ mySessions: SessionInfo[], myReadingStats: ReadingStats }>(PROFILE))
const stats = computed(() => profile.data.value?.myReadingStats)
const memberSince = computed(() => (user.value?.createdAt
  ? new Date(user.value.createdAt).toLocaleDateString('pt-BR', { month: 'long', year: 'numeric' })
  : ''))

// ----- account --------------------------------------------------------------------
const name = ref(user.value?.displayName ?? '')
const nameError = ref<string | null>(null)
const savingName = ref(false)
const nameChanged = computed(() => name.value.trim() !== (user.value?.displayName ?? ''))
async function saveName() {
  const value = name.value.trim()
  nameError.value = value ? null : 'Informe um nome.'
  if (nameError.value) return
  savingName.value = true
  try {
    const d = await api.request<{ updateProfile: User }>(UPDATE_PROFILE, { name: value })
    user.value = d.updateProfile
    name.value = d.updateProfile.displayName
    // the name is on the public page too
    void page.refresh()
    toast.push({ title: 'Nome atualizado', tone: 'ok' })
  }
  catch (e) {
    nameError.value = errorMessage(e)
  }
  finally {
    savingName.value = false
  }
}

// ----- public page ------------------------------------------------------------------
const page = useAsync(async () => (await api.request<{ myProfile: MyProfile }>(MY_PROFILE)).myProfile)
watch(page.data, async (p, before) => {
  if (!p || before || !useRoute().hash) return
  await nextTick()
  document.querySelector(useRoute().hash)?.scrollIntoView()
})

// ----- security -------------------------------------------------------------------
const pw = reactive({ current: '', next: '' })
const pwErrors = reactive<{ current: string | null, next: string | null }>({ current: null, next: null })
const savingPw = ref(false)
async function changePassword() {
  pwErrors.current = pw.current ? null : 'Informe a senha atual.'
  pwErrors.next = passwordProblem(pw.next)
  if (!pwErrors.next && pw.next === pw.current) pwErrors.next = 'A nova senha precisa ser diferente da atual.'
  const first = pwErrors.current ? 'senha-atual' : pwErrors.next ? 'senha-nova' : null
  if (first) {
    document.getElementById(first)?.focus()
    return
  }
  savingPw.value = true
  try {
    await api.request(CHANGE_PASSWORD, { current: pw.current, next: pw.next })
    pw.current = ''
    pw.next = ''
    toast.push({ title: 'Senha alterada', description: 'As sessões nos outros aparelhos foram encerradas.', tone: 'ok' })
    await profile.refresh()
  }
  catch (e) {
    if (e instanceof ApiError && e.fieldError('currentPassword')) pwErrors.current = 'Senha atual incorreta.'
    else if (e instanceof ApiError && e.fieldError('newPassword')) pwErrors.next = passwordProblem(pw.next) ?? 'Senha não aceita. Tente outra.'
    else toast.push({ title: 'Não foi possível alterar a senha', description: errorMessage(e), tone: 'danger' })
  }
  finally {
    savingPw.value = false
  }
}

const twoFactor = useAsync(async () => (await api.request<{ myTwoFactor: TwoFactorStatus }>(MY_TWO_FACTOR)).myTwoFactor)
async function twoFactorChanged() {
  await Promise.all([twoFactor.refresh(), profile.refresh()])
}

// ----- reading preferences (this browser) ---------------------------------------------
const themeOptions = computed(() => preferences.map(p => ({ value: p, label: THEME_LABEL[p] })))
const themeModel = computed({ get: () => preference.value, set: v => v && setTheme(v) })
const MODE_OPTIONS = [
  { value: 'work', label: 'Seguir a obra' },
  { value: 'vertical', label: 'Vertical (rolagem)' },
  { value: 'paged', label: 'Página a página' },
  { value: 'double', label: 'Página dupla' },
  { value: 'horizontal', label: 'Horizontal (rolagem)' },
]
const modeModel = computed({
  get: () => settings.value.mode ?? 'work',
  set: (v: string | null) => {
    settings.value.mode = !v || v === 'work' ? null : v as ReaderMode
  },
})
const APPEARANCE_OPTIONS: { value: ReaderAppearance, label: string }[] = [
  { value: 'dark', label: 'Escuro' },
  { value: 'light', label: 'Claro' },
  { value: 'sepia', label: 'Sépia' },
  { value: 'site', label: 'Igual ao site' },
]
const appearanceModel = computed({
  get: () => settings.value.appearance,
  set: (v: string | null) => {
    if (v) settings.value.appearance = v as ReaderAppearance
  },
})

// ----- sessions -------------------------------------------------------------------
const sessions = computed(() => [...(profile.data.value?.mySessions ?? [])].sort((a, b) => Number(b.current) - Number(a.current)))
const revoking = ref<string | null>(null)
async function revoke(id: string) {
  revoking.value = id
  try {
    await api.request(REVOKE_SESSION, { id })
    toast.push({ title: 'Sessão encerrada', tone: 'ok' })
    await profile.refresh()
  }
  catch (e) {
    toast.push({ title: 'Não foi possível encerrar a sessão', description: errorMessage(e), tone: 'danger' })
  }
  finally {
    revoking.value = null
  }
}

const confirmLogoutAll = ref(false)
const loggingOut = ref(false)
async function logoutEverywhere() {
  loggingOut.value = true
  try {
    await api.request(LOGOUT_ALL)
    clear()
    await navigateTo('/entrar')
  }
  catch (e) {
    toast.push({ title: 'Não foi possível sair', description: errorMessage(e), tone: 'danger' })
  }
  finally {
    loggingOut.value = false
  }
}
</script>

<template>
  <div class="profile">
    <header class="identity">
      <UserAvatar
        :name="user?.displayName"
        size="lg"
      />
      <div>
        <h1>{{ user?.displayName }}</h1>
        <p class="muted">
          @{{ user?.username }} · {{ user?.email }}
        </p>
        <p
          v-if="memberSince"
          class="muted small"
        >
          Lendo no Mangytoons desde {{ memberSince }}
        </p>
      </div>
    </header>

    <section
      class="card"
      aria-labelledby="h-stats"
    >
      <h2 id="h-stats">
        Sua leitura
      </h2>
      <StateBlock
        :pending="profile.pending.value && !profile.data.value"
        :error="profile.error.value && !profile.data.value ? profile.error.value : null"
        @retry="profile.refresh"
      >
        <dl
          v-if="stats"
          class="stats"
        >
          <div><dt>Capítulos lidos</dt><dd>{{ stats.chaptersCompleted }}</dd></div>
          <div><dt>Capítulos iniciados</dt><dd>{{ stats.chaptersStarted }}</dd></div>
          <div><dt>Obras iniciadas</dt><dd>{{ stats.worksStarted }}</dd></div>
          <div><dt>Páginas</dt><dd>{{ stats.pagesRead }}</dd></div>
          <div><dt>Favoritas</dt><dd>{{ stats.favorites }}</dd></div>
          <div><dt>Na biblioteca</dt><dd>{{ stats.library.total }}</dd></div>
          <div><dt>Dias ativos (30 d)</dt><dd>{{ stats.activeDaysLast30 }}</dd></div>
        </dl>
        <p
          v-if="stats?.lastReadAt"
          class="muted small"
        >
          Última leitura {{ relativeTime(stats.lastReadAt) }} ·
          <NuxtLink to="/biblioteca?aba=historico">
            Ver histórico
          </NuxtLink>
        </p>
      </StateBlock>
    </section>

    <section
      class="card"
      aria-labelledby="h-conta"
    >
      <h2 id="h-conta">
        Conta
      </h2>
      <form
        class="inline-form"
        novalidate
        @submit.prevent="saveName"
      >
        <UiField
          id="nome"
          label="Nome de exibição"
          hint="Como você aparece no site."
          :error="nameError"
        >
          <UiInput
            v-model="name"
            aria-required="true"
            maxlength="64"
            autocomplete="nickname"
            @input="nameError = null"
          />
        </UiField>
        <UiButton
          type="submit"
          :disabled="!nameChanged"
          :loading="savingName"
        >
          Salvar nome
        </UiButton>
      </form>
    </section>

    <section
      class="card"
      aria-labelledby="h-publico"
    >
      <h2 id="h-publico">
        Perfil público
      </h2>
      <StateBlock
        :pending="page.pending.value && !page.data.value"
        :error="page.data.value ? null : page.error.value"
        @retry="page.refresh"
      >
        <PublicProfileForm
          v-if="page.data.value"
          :profile="page.data.value"
          @saved="page.data.value = $event"
        />
      </StateBlock>
    </section>

    <section
      class="card"
      aria-labelledby="h-pessoas"
    >
      <h2 id="h-pessoas">
        Pessoas
      </h2>
      <MyPeople />
    </section>

    <MyGroups />

    <section
      class="card"
      aria-labelledby="h-seguranca"
    >
      <h2 id="h-seguranca">
        Segurança
      </h2>
      <form
        class="stack"
        novalidate
        @submit.prevent="changePassword"
      >
        <UiField
          id="senha-atual"
          label="Senha atual"
          :error="pwErrors.current"
        >
          <PasswordInput
            v-model="pw.current"
            aria-required="true"
            autocomplete="current-password"
            @input="pwErrors.current = null"
          />
        </UiField>
        <UiField
          id="senha-nova"
          label="Nova senha"
          :error="pwErrors.next"
        >
          <PasswordInput
            v-model="pw.next"
            aria-required="true"
            autocomplete="new-password"
            also-described-by="senha-nova-forca"
            @input="pwErrors.next = null"
          />
          <PasswordStrength
            id="senha-nova-forca"
            :password="pw.next"
          />
        </UiField>
        <p class="muted small">
          Ao trocar a senha, as sessões nos outros aparelhos são encerradas.
        </p>
        <div>
          <UiButton
            type="submit"
            :disabled="!pw.current && !pw.next"
            :loading="savingPw"
          >
            Alterar senha
          </UiButton>
        </div>
      </form>
    </section>

    <section
      v-if="twoFactor.data.value?.available"
      class="card"
      aria-labelledby="h-duas-etapas"
    >
      <h2 id="h-duas-etapas">
        Verificação em duas etapas
      </h2>
      <UiTwoFactor
        :status="twoFactor.data.value"
        :request="api.request"
        :describe-error="errorMessage"
        @changed="twoFactorChanged"
      />
    </section>

    <section
      class="card"
      aria-labelledby="h-preferencias"
    >
      <h2 id="h-preferencias">
        Preferências de leitura
      </h2>
      <p class="muted small">
        Guardadas neste navegador. No leitor, "Ajustes" (tecla S) muda tudo isso a qualquer momento.
      </p>
      <div class="prefs">
        <UiField
          id="pref-tema"
          label="Tema do site"
        >
          <UiSelect
            v-model="themeModel"
            :options="themeOptions"
          />
        </UiField>
        <UiField
          id="pref-modo"
          label="Modo de leitura padrão"
        >
          <UiSelect
            v-model="modeModel"
            :options="MODE_OPTIONS"
          />
        </UiField>
        <UiField
          id="pref-aparencia"
          label="Cores no leitor"
        >
          <UiSelect
            v-model="appearanceModel"
            :options="APPEARANCE_OPTIONS"
          />
        </UiField>
      </div>
      <label class="check">
        <input
          v-model="settings.autoAdvance"
          type="checkbox"
        > Abrir o próximo capítulo ao terminar
      </label>
    </section>

    <section
      id="sugestoes"
      class="card"
      aria-labelledby="h-sugestoes"
    >
      <h2 id="h-sugestoes">
        Sugestões
      </h2>
      <SuggestionSettings />
    </section>

    <section
      class="card"
      aria-labelledby="h-avisos"
    >
      <h2 id="h-avisos">
        Notificações
      </h2>
      <NoticeSettings />
      <section
        v-if="ads.choice.value || ads.offered.value"
        class="card"
        aria-labelledby="h-anuncios"
      >
        <h2 id="h-anuncios">
          {{ ads.network.value === 'adsterra' ? 'Anúncios da Adsterra' : 'Anúncios do Google' }}
        </h2>
        <p>{{ ads.choice.value === 'yes' ? 'Você aceitou neste navegador.' : ads.choice.value === 'no' ? 'Você recusou neste navegador.' : 'Você ainda não escolheu.' }}</p>
        <UiButton @click="ads.asking.value = true">
          Mudar a escolha
        </UiButton>
      </section>
    </section>

    <section
      class="card"
      aria-labelledby="h-sessoes"
    >
      <h2 id="h-sessoes">
        Sessões ativas
      </h2>
      <ul
        v-if="sessions.length"
        class="sessions"
      >
        <li
          v-for="s in sessions"
          :key="s.id"
        >
          <component
            :is="isMobileDevice(s.userAgent) ? Smartphone : Monitor"
            class="device-icon"
            :size="22"
            aria-hidden="true"
          />
          <div class="session-text">
            <strong>{{ deviceName(s.userAgent) }}</strong>
            <UiBadge
              v-if="s.current"
              tone="ok"
            >
              Este dispositivo
            </UiBadge>
            <span class="muted small">
              Último uso {{ relativeTime(s.lastUsedAt) }}<template v-if="s.ip"> · {{ s.ip }}</template>
            </span>
          </div>
          <UiButton
            v-if="!s.current"
            size="sm"
            variant="secondary"
            :loading="revoking === s.id"
            :aria-label="`Encerrar sessão: ${deviceName(s.userAgent)}, último uso ${relativeTime(s.lastUsedAt)}`"
            @click="revoke(s.id)"
          >
            Encerrar
          </UiButton>
        </li>
      </ul>
      <div>
        <UiButton
          variant="danger"
          :icon="LogOut"
          @click="confirmLogoutAll = true"
        >
          Sair de todos os dispositivos
        </UiButton>
      </div>
    </section>

    <section
      class="card"
      aria-labelledby="h-dados"
    >
      <h2 id="h-dados">
        Seus dados
      </h2>
      <MyData />
    </section>

    <UiDialog
      v-model:open="confirmLogoutAll"
      title="Sair de todos os dispositivos?"
      description="Todas as sessões serão encerradas, inclusive esta. Você vai precisar entrar de novo."
      size="sm"
    >
      <template #footer>
        <UiButton
          variant="ghost"
          @click="confirmLogoutAll = false"
        >
          Cancelar
        </UiButton>
        <UiButton
          variant="danger"
          :loading="loggingOut"
          @click="logoutEverywhere"
        >
          Sair de todos
        </UiButton>
      </template>
    </UiDialog>
  </div>
</template>

<style scoped>
.profile {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-5);
  max-width: 48rem;
  margin-inline: auto;
}

.identity {
  display: flex;
  align-items: center;
  gap: var(--space-5);
}

.identity h1 {
  margin: 0;
}

.identity p {
  margin: var(--space-1) 0 0;
  overflow-wrap: anywhere;
}

.card {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-4);
}

.card h2 {
  margin: 0;
  font-size: var(--text-lg);
}

.card > p {
  margin: 0;
}

.small {
  font-size: var(--text-sm);
}

.stats {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(7rem, 1fr));
  gap: var(--space-3);
  margin: 0;
}

.stats div {
  padding: var(--space-3);
  border-radius: var(--radius-md);
  background: var(--surface-2);
}

.stats dt {
  font-size: var(--text-sm);
  color: var(--muted);
}

.stats dd {
  margin: 0;
  font-family: var(--font-display);
  font-size: var(--text-2xl);
  font-weight: var(--weight-bold);
}

.inline-form {
  display: grid;
  grid-template-columns: 1fr auto;
  align-items: start;
  gap: var(--space-3);
}

/* aligns the button with the input, below the label */
.inline-form > :last-child {
  margin-top: calc(1lh + var(--space-1-5));
}

.inline-form .field,
.stack .field,
.prefs .field {
  margin: 0;
}

.stack {
  display: grid;
  gap: var(--space-4);
}

.stack p {
  margin: 0;
}

.prefs {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(12rem, 100%), 1fr));
  gap: var(--space-4);
}

.check {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.sessions {
  display: grid;
  margin: 0;
  padding: 0;
  list-style: none;
}

.sessions li {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-3) 0;
  border-bottom: var(--border-width) solid var(--border);
}

.sessions li:first-child {
  padding-top: 0;
}

.device-icon {
  flex: none;
  color: var(--muted);
}

.session-text {
  display: flex;
  flex: 1;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-1) var(--space-2);
  min-width: 0;
}

.session-text .small {
  flex-basis: 100%;
}

@media (width < 640px) {
  .identity {
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-3);
  }

  .inline-form {
    grid-template-columns: 1fr;
  }

  .inline-form > :last-child {
    margin-top: 0;
  }
}
</style>
