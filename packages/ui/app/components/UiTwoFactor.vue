<script setup lang="ts">
import { Copy, ShieldCheck } from 'lucide-vue-next'
import type { TwoFactorStatus } from '../utils/two-factor'
import { CONFIRM_TWO_FACTOR, DISABLE_TWO_FACTOR, RENEW_RECOVERY_CODES, START_TWO_FACTOR } from '../utils/two-factor'

/**
 * Sign-in in two steps of the account: turning it on, new recovery codes and
 * turning it off. The same in the reader and in the panel, which bring how to
 * call the API and how to tell its errors.
 */
const props = defineProps<{
  status: TwoFactorStatus
  request: <T>(query: string, variables?: Record<string, unknown>) => Promise<T>
  describeError: (e: unknown) => string
}>()
const emit = defineEmits<{ changed: [] }>()

type Step = 'idle' | 'password' | 'scan' | 'codes' | 'renew' | 'disable'
const step = ref<Step>('idle')
const password = ref('')
const code = ref('')
const errors = reactive<{ password: string | null, code: string | null, other: string }>({ password: null, code: null, other: '' })
const setup = ref<{ secret: string, uri: string } | null>(null)
const codes = ref<string[]>([])
const busy = ref(false)
const copied = ref('')
const root = useTemplateRef<HTMLElement>('root')
const grouped = computed(() => setup.value?.secret.match(/.{1,4}/g)?.join(' ') ?? '')

/** Each step starts at its first field, or at its title. */
async function go(to: Step) {
  step.value = to
  password.value = ''
  code.value = ''
  copied.value = ''
  Object.assign(errors, { password: null, code: null, other: '' })
  await nextTick()
  root.value?.querySelector<HTMLElement>('input, [tabindex="-1"], button')?.focus()
}

async function run(action: () => Promise<void>) {
  const asksPassword = step.value !== 'scan'
  const asksCode = step.value !== 'password'
  errors.other = ''
  errors.password = asksPassword && !password.value ? 'Informe a senha.' : null
  errors.code = asksCode && !code.value.trim() ? 'Informe o código.' : null
  const first = errors.password ? 'dois-senha' : errors.code ? 'dois-codigo' : null
  if (first) return document.getElementById(first)?.focus()
  busy.value = true
  try {
    await action()
  }
  catch (e) {
    const fields = (e as { fields?: { field: string }[] }).fields ?? []
    if (fields.some(f => f.field === 'password')) errors.password = 'Senha incorreta.'
    else if (fields.some(f => f.field === 'code')) errors.code = 'Código incorreto ou já usado. Confira a hora do celular e tente o próximo.'
    else errors.other = props.describeError(e)
  }
  finally {
    busy.value = false
  }
}

const start = () => run(async () => {
  setup.value = (await props.request<{ startTwoFactor: { secret: string, uri: string } }>(START_TWO_FACTOR, { p: password.value })).startTwoFactor
  await go('scan')
})
const confirm = () => run(async () => {
  codes.value = (await props.request<{ confirmTwoFactor: string[] }>(CONFIRM_TWO_FACTOR, { c: code.value })).confirmTwoFactor
  setup.value = null
  await go('codes')
})
const both = () => run(async () => {
  const v = { p: password.value, c: code.value }
  if (step.value === 'renew') {
    codes.value = (await props.request<{ renewRecoveryCodes: string[] }>(RENEW_RECOVERY_CODES, v)).renewRecoveryCodes
    return go('codes')
  }
  await props.request(DISABLE_TWO_FACTOR, v)
  await finish()
})

async function finish() {
  codes.value = []
  emit('changed')
  await go('idle')
}

async function copy(text: string) {
  try {
    await navigator.clipboard.writeText(text)
    copied.value = 'Copiado.'
  }
  catch {
    copied.value = 'Não deu para copiar. Selecione o texto e copie.'
  }
}
</script>

<template>
  <div
    ref="root"
    class="two-factor"
  >
    <template v-if="step === 'idle'">
      <p v-if="status.enabled">
        <UiBadge tone="ok">
          Ligada
        </UiBadge>
        Ao entrar, além da senha, pedimos um código do seu aplicativo autenticador.
      </p>
      <p v-else>
        Mesmo com a sua senha, ninguém entra sem um código que só o seu celular mostra. Você precisa de um aplicativo autenticador, como Google Authenticator, Microsoft Authenticator ou Aegis.
      </p>
      <p
        v-if="status.enabled"
        :class="status.recoveryCodesLeft < 3 ? 'alert alert-warn' : 'muted'"
      >
        {{ status.recoveryCodesLeft === 1 ? 'Resta 1 código de recuperação.' : `Restam ${status.recoveryCodesLeft} códigos de recuperação.` }}
        <template v-if="status.recoveryCodesLeft < 3">
          Gere novos para não ficar sem.
        </template>
      </p>
      <p
        v-if="status.enabled && status.required"
        class="muted"
      >
        O painel exige a verificação em duas etapas; por isso, você não pode desligá-la.
      </p>
      <div class="actions">
        <UiButton
          v-if="!status.enabled"
          variant="primary"
          :icon="ShieldCheck"
          @click="go('password')"
        >
          Ligar as duas etapas
        </UiButton>
        <template v-else>
          <UiButton @click="go('renew')">
            Gerar novos códigos
          </UiButton>
          <UiButton
            v-if="!status.required"
            variant="danger"
            @click="go('disable')"
          >
            Desligar
          </UiButton>
        </template>
      </div>
    </template>

    <template v-else-if="step === 'codes'">
      <h3 tabindex="-1">
        Guarde seus códigos de recuperação
      </h3>
      <p>
        Se você perder o celular, cada código entra <strong>uma vez</strong> no lugar do código do aplicativo. Eles não aparecem de novo: anote ou guarde em um gerenciador de senhas.
      </p>
      <ul
        class="codes"
        aria-label="Códigos de recuperação"
      >
        <li
          v-for="c in codes"
          :key="c"
        >
          <code>{{ c }}</code>
        </li>
      </ul>
      <div class="actions">
        <UiButton
          :icon="Copy"
          @click="copy(codes.join('\n'))"
        >
          Copiar códigos
        </UiButton>
        <UiButton
          variant="primary"
          @click="finish"
        >
          Já guardei
        </UiButton>
      </div>
    </template>

    <form
      v-else
      novalidate
      @submit.prevent="step === 'password' ? start() : step === 'scan' ? confirm() : both()"
    >
      <template v-if="step === 'scan' && setup">
        <p>
          No aplicativo autenticador, adicione uma conta e aponte a câmera para o código abaixo.
        </p>
        <UiQrCode
          :text="setup.uri"
          label="Código QR para o aplicativo autenticador"
        />
        <p>
          Está no celular? <a :href="setup.uri">Abra no aplicativo</a> ou digite esta chave nele:
        </p>
        <p class="key">
          <code>{{ grouped }}</code>
          <UiButton
            size="sm"
            :icon="Copy"
            @click="copy(setup.secret)"
          >
            Copiar chave
          </UiButton>
        </p>
      </template>
      <p v-else-if="step === 'renew'">
        Os códigos antigos param de funcionar.
      </p>
      <p v-else-if="step === 'disable'">
        Para entrar, vai bastar a senha.
      </p>

      <UiField
        v-if="step !== 'scan'"
        id="dois-senha"
        label="Sua senha"
        :error="errors.password"
      >
        <UiInput
          v-model="password"
          type="password"
          aria-required="true"
          autocomplete="current-password"
        />
      </UiField>
      <UiField
        v-if="step !== 'password'"
        id="dois-codigo"
        :label="step === 'scan' ? 'Código de 6 dígitos que o aplicativo mostra' : 'Código do aplicativo ou de recuperação'"
        :error="errors.code"
      >
        <UiInput
          v-model="code"
          aria-required="true"
          autocomplete="one-time-code"
          autocapitalize="characters"
          spellcheck="false"
          maxlength="32"
          :inputmode="step === 'scan' ? 'numeric' : 'text'"
        />
      </UiField>
      <p
        v-if="errors.other"
        class="alert alert-error"
        role="alert"
      >
        {{ errors.other }}
      </p>
      <p
        v-if="step === 'scan'"
        class="muted"
      >
        Ao ligar, as sessões nos outros aparelhos são encerradas.
      </p>
      <div class="actions">
        <UiButton
          type="submit"
          :variant="step === 'disable' ? 'danger' : 'primary'"
          :loading="busy"
        >
          {{ step === 'password' ? 'Continuar' : step === 'scan' ? 'Ligar' : step === 'renew' ? 'Gerar novos códigos' : 'Desligar' }}
        </UiButton>
        <UiButton
          variant="ghost"
          @click="go('idle')"
        >
          Cancelar
        </UiButton>
      </div>
    </form>
    <p
      class="muted copied"
      role="status"
    >
      {{ copied }}
    </p>
  </div>
</template>

<style scoped>
.two-factor,
form {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-4);
}

p,
h3,
.field {
  margin: 0;
}

h3 {
  font-size: var(--text-md);
}

.copied:empty {
  display: none;
}

.actions,
.key {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-3);
}

.key code {
  overflow-wrap: anywhere;
}

.codes {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 12rem), 1fr));
  gap: var(--space-2);
  margin: 0;
  padding: var(--space-4);
  border-radius: var(--radius-md);
  background: var(--surface-2);
  list-style: none;
}
</style>
