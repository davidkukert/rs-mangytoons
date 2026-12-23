<script setup lang="ts">
import { ApiError } from '#web-core/graphql'
import { SET_ADULT_WORKS, SET_APP_MIN_VERSION, SET_TWO_FACTOR_FOR_STAFF, SITE_SETTINGS } from '~/graphql/operations'
import type { SiteSettings } from '~/graphql/types'

/** Choices for the whole site, all off at first. */
useHead({ title: 'Segurança — Mangytoons Admin' })
const api = useApi()
const { confirm } = useConfirm()
const state = useAsync(async () => {
  const d = await api.request<{ siteSettings: SiteSettings, myTwoFactor: TwoFactorStatus }>(SITE_SETTINGS)
  return { ...d.siteSettings, mine: d.myTwoFactor }
})
const s = computed(() => state.data.value)
const busy = ref<string | null>(null)

async function change(key: string, query: string, v: Record<string, unknown>, done: string) {
  busy.value = key
  if (await withFeedback(() => api.request(query, v), done)) await state.refresh()
  busy.value = null
}

async function toggleStaff() {
  const on = !s.value!.twoFactorForStaff
  const waiting = s.value!.staffWithoutTwoFactor
  if (on && !await confirm({
    title: 'Exigir a verificação em duas etapas?',
    message: waiting
      ? `${waiting === 1 ? '1 pessoa da equipe ainda não ligou a sua e fica' : `${waiting} pessoas da equipe ainda não ligaram a sua e ficam`} sem acesso ao painel até ligar.`
      : 'Toda a equipe já usa. Quem receber um cargo depois também vai precisar ligar.',
    confirmLabel: 'Exigir',
  })) return
  await change('staff', SET_TWO_FACTOR_FOR_STAFF, { e: on }, on ? 'O painel agora exige as duas etapas.' : 'As duas etapas voltaram a ser opcionais.')
}

const responsible = ref(false)
async function toggleAdult() {
  const on = !s.value!.adultWorks
  if (!on && !await confirm({
    title: 'Tirar as obras adultas do ar?',
    message: 'Os leitores deixam de vê-las. Nada é apagado: ao liberar de novo, tudo volta como estava.',
    confirmLabel: 'Tirar do ar',
    danger: true,
  })) return
  await change('adult', SET_ADULT_WORKS, { e: on, r: responsible.value }, on ? 'Obras adultas liberadas.' : 'Obras adultas fora do ar.')
  responsible.value = false
}

const minVersion = ref('')
const versionError = ref('')
watch(s, (v) => {
  minVersion.value = v?.appMinVersion ?? ''
})
async function saveMinVersion() {
  const v = minVersion.value.trim()
  versionError.value = !v || /^\d{1,3}(\.\d{1,3}){2}$/.test(v) ? '' : 'Use três números, como 0.8.0.'
  if (versionError.value) return
  if (v && !await confirm({
    title: `Exigir a versão ${v} do aplicativo?`,
    message: 'Quem tiver uma mais antiga só volta a ler, com internet, depois de atualizar. Confira antes se a nova já pode ser baixada.',
    confirmLabel: 'Exigir',
  })) return
  busy.value = 'app'
  try {
    await api.request(SET_APP_MIN_VERSION, { v: v || null })
    useToast().ok(v ? `O aplicativo agora precisa ser a versão ${v} ou mais nova.` : 'Todas as versões do aplicativo funcionam.')
    await state.refresh()
  }
  catch (e) {
    versionError.value = e instanceof ApiError && e.fieldError('version') === 'newer than this site' ? 'Esta versão ainda não existe: é mais nova que a do site.' : errorMessage(e)
  }
  busy.value = null
}
</script>

<template>
  <div>
    <h1>Segurança</h1>
    <StateBlock
      :pending="state.pending.value && !s"
      :error="s ? null : state.error.value"
      @retry="state.refresh"
    >
      <div
        v-if="s"
        class="cards"
      >
        <section
          class="card"
          aria-labelledby="h-equipe"
        >
          <h2 id="h-equipe">
            Duas etapas para a equipe
            <UiBadge :tone="s.twoFactorForStaff ? 'ok' : 'neutral'">
              {{ s.twoFactorForStaff ? 'Exigida' : 'Opcional' }}
            </UiBadge>
          </h2>
          <p>
            Quando exigida, o painel só abre para quem entra com a senha e um código do celular. Para os leitores, continua opcional.
          </p>
          <p class="muted">
            {{ s.staffWithoutTwoFactor === 0 ? 'Toda a equipe já usa.' : s.staffWithoutTwoFactor === 1 ? '1 pessoa da equipe ainda não usa.' : `${s.staffWithoutTwoFactor} pessoas da equipe ainda não usam.` }}
          </p>
          <p v-if="!s.twoFactorForStaff && !s.mine.enabled">
            Para exigir, ligue primeiro a sua em
            <!-- eslint-disable-next-line vue/singleline-html-element-content-newline -->
            <NuxtLink to="/minha-conta">Minha conta</NuxtLink>.
          </p>
          <UiButton
            v-else
            :variant="s.twoFactorForStaff ? 'secondary' : 'primary'"
            :loading="busy === 'staff'"
            @click="toggleStaff"
          >
            {{ s.twoFactorForStaff ? 'Deixar opcional' : 'Exigir da equipe' }}
          </UiButton>
        </section>

        <section
          class="card"
          aria-labelledby="h-adultas"
        >
          <h2 id="h-adultas">
            Obras adultas
            <UiBadge :tone="s.adultWorks ? 'warn' : 'neutral'">
              {{ s.adultWorks ? 'Liberadas' : 'Desativadas' }}
            </UiBadge>
          </h2>
          <p>
            Desativadas, dá para cadastrar obras com classificação “Adulto” como rascunho, mas não publicar. As já publicadas saem do ar sem perder nada.
          </p>
          <p
            v-if="s.offAir"
            class="muted"
          >
            {{ s.offAir === 1 ? '1 obra publicada está fora do ar.' : `${s.offAir} obras publicadas estão fora do ar.` }}
          </p>
          <template v-if="!s.adultWorks">
            <div class="alert alert-warn">
              <p>
                Antes de liberar: a lei brasileira (ECA Digital, Lei 15.211/2025) não aceita só a idade declarada pela pessoa. É preciso um serviço de verificação de idade, que o Mangytoons <strong>ainda não tem</strong>, e a orientação de um advogado.
              </p>
            </div>
            <label class="check">
              <input
                v-model="responsible"
                type="checkbox"
              >
              Tenho a verificação de idade e a orientação jurídica, e respondo por esta escolha.
            </label>
          </template>
          <UiButton
            :variant="s.adultWorks ? 'secondary' : 'danger'"
            :disabled="!s.adultWorks && !responsible"
            :loading="busy === 'adult'"
            @click="toggleAdult"
          >
            {{ s.adultWorks ? 'Tirar do ar' : 'Liberar obras adultas' }}
          </UiButton>
        </section>

        <section
          class="card"
          aria-labelledby="h-aplicativo"
        >
          <h2 id="h-aplicativo">
            Aplicativo Android
            <UiBadge :tone="s.appMinVersion ? 'warn' : 'neutral'">
              {{ s.appMinVersion ? `A partir da ${s.appMinVersion}` : 'Qualquer versão' }}
            </UiBadge>
          </h2>
          <p>
            Use só quando for indispensável, como numa falha de segurança. Versões mais antigas param e pedem para atualizar. As anteriores à 0.8.0 não conhecem este aviso e continuam abrindo.
          </p>
          <form
            class="version"
            novalidate
            @submit.prevent="saveMinVersion"
          >
            <UiField
              id="versao-minima"
              label="Versão mínima"
              hint="Vazio: qualquer versão funciona."
              :error="versionError"
            >
              <UiInput
                v-model="minVersion"
                inputmode="decimal"
                maxlength="11"
                placeholder="0.8.0"
              />
            </UiField>
            <UiButton
              type="submit"
              :disabled="minVersion.trim() === (s.appMinVersion ?? '')"
              :loading="busy === 'app'"
            >
              Salvar
            </UiButton>
          </form>
        </section>
      </div>
    </StateBlock>
  </div>
</template>

<style scoped>
.cards {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 22rem), 1fr));
  gap: var(--space-4);
}

.card {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-3);
  align-content: start;
  justify-items: start;
}

h2 {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  align-items: center;
  margin: 0;
  font-size: var(--text-lg);
}

p {
  margin: 0;
}

.version {
  display: grid;
  gap: var(--space-3);
  justify-items: start;
  width: 100%;
}

.check {
  display: flex;
  gap: var(--space-2);
  align-items: baseline;
}
</style>
