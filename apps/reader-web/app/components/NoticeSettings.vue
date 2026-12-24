<script setup lang="ts">
import { BellOff, BellRing } from 'lucide-vue-next'
import { NOTICE_SETTINGS, SEND_EMAIL_CONFIRMATION, SET_NOTIFICATION_PREFERENCE } from '~/graphql/operations'
import type { DeliveryOptions, NotificationPreference } from '~/graphql/types'

/** What the account wants to hear about, and where: bell, push or daily e-mail. */
const api = useApi()
const toast = useUiToast()
const push = usePush()
const { user } = useSession()
const { parts } = useSiteParts()

const settings = useAsync(() => api.request<{ notificationPreferences: NotificationPreference[], deliveryOptions: DeliveryOptions }>(NOTICE_SETTINGS))
const options = computed(() => settings.data.value?.deliveryOptions)

const TOPICS = computed<{ topic: NotificationPreference['topic'], label: string }[]>(() => [
  { topic: 'NEW_CHAPTER', label: 'Capítulos novos do que leio ou favoritei' },
  { topic: 'COMMENT_REPLY', label: 'Respostas aos meus comentários' },
  { topic: 'NEW_LIST', label: 'Listas novas de quem sigo' },
  ...(parts.value.sales ? [{ topic: 'ACCESS_ENDING' as const, label: 'Fim da minha assinatura' }] : []),
])
const CHANNEL_LABEL: Record<NotificationPreference['channel'], string> = { BELL: 'Sino', PUSH: 'Push', EMAIL: 'E-mail' }
const channels = computed(() => (['BELL', 'PUSH', 'EMAIL'] as const).filter(c =>
  c === 'BELL' || (c === 'PUSH' ? options.value?.pushPublicKey : options.value?.emailAvailable)))
const choice = (topic: string, channel: string) => settings.data.value?.notificationPreferences.find(p => p.topic === topic && p.channel === channel)
const anyOn = (channel: string) => !!settings.data.value?.notificationPreferences.some(p => p.channel === channel && p.enabled)

const saving = ref(false)
async function run(fn: () => Promise<void>) {
  if (saving.value) return
  saving.value = true
  try {
    await fn()
  }
  catch (e) {
    toast.push({ title: 'Não foi possível salvar', description: errorMessage(e), tone: 'danger' })
  }
  finally {
    saving.value = false
  }
}

const pushProblem = ref<string | null>(null)
async function pushOn() {
  if (!options.value?.pushPublicKey) return
  pushProblem.value = await push.enable(options.value.pushPublicKey)
  options.value.pushHere = !pushProblem.value
}
const togglePush = () => run(async () => {
  if (!options.value?.pushHere) return pushOn()
  await push.disable()
  options.value.pushHere = false
})

async function sendLink() {
  await api.request(SEND_EMAIL_CONFIRMATION)
  toast.push({ title: 'Link enviado', description: `Confira o e-mail ${user.value?.email}.`, tone: 'ok' })
}
const resend = () => run(sendLink)

const set = (p: NotificationPreference, box: HTMLInputElement) => run(async () => {
  const enabled = box.checked
  const first = enabled && !anyOn(p.channel)
  try {
    await api.request(SET_NOTIFICATION_PREFERENCE, { t: p.topic, c: p.channel, e: enabled })
  }
  catch (e) {
    box.checked = p.enabled
    throw e
  }
  p.enabled = enabled
  toast.push({ title: enabled ? 'Aviso ligado' : 'Aviso desligado', tone: 'ok' })
  if (p.channel === 'PUSH' && first && !options.value?.pushHere) await pushOn()
  if (p.channel === 'EMAIL' && first && !options.value?.emailConfirmed) await sendLink()
})
</script>

<template>
  <StateBlock
    :pending="settings.pending.value && !settings.data.value"
    :error="settings.data.value ? null : settings.error.value"
    @retry="settings.refresh"
  >
    <div
      v-if="settings.data.value"
      class="notices"
    >
      <p class="muted">
        O sino fica no site{{ channels.includes('PUSH') ? ', o push chega mesmo com o site fechado' : '' }}{{ channels.includes('EMAIL') ? `${channels.includes('PUSH') ? ' e' : ','} o e-mail é um resumo por dia, às 8h de Brasília` : '' }}. As escolhas valem para todos os seus aparelhos.
      </p>
      <fieldset
        v-for="t in TOPICS"
        :key="t.topic"
      >
        <legend>{{ t.label }}</legend>
        <label
          v-for="c in channels"
          :key="c"
        >
          <input
            type="checkbox"
            :checked="choice(t.topic, c)?.enabled"
            :disabled="saving"
            @change="set(choice(t.topic, c)!, $event.target as HTMLInputElement)"
          > {{ CHANNEL_LABEL[c] }}
        </label>
      </fieldset>
      <div
        v-if="options?.pushPublicKey && (anyOn('PUSH') || options.pushHere)"
        class="state"
      >
        <p>
          {{ options.pushHere ? 'Este aparelho recebe os avisos por push.' : 'Este aparelho ainda não recebe push.' }}
        </p>
        <UiButton
          size="sm"
          :icon="options.pushHere ? BellOff : BellRing"
          :loading="saving"
          @click="togglePush"
        >
          {{ options.pushHere ? 'Desligar neste aparelho' : 'Ligar neste aparelho' }}
        </UiButton>
        <p
          v-if="pushProblem"
          class="field-error"
          role="alert"
        >
          {{ pushProblem }}
        </p>
      </div>
      <div
        v-if="options?.emailAvailable && anyOn('EMAIL') && !options.emailConfirmed"
        class="state"
      >
        <p>
          Falta confirmar seu endereço: abra o link que enviamos para <strong>{{ user?.email }}</strong>. O resumo só começa depois disso.
        </p>
        <UiButton
          size="sm"
          :loading="saving"
          @click="resend"
        >
          Enviar de novo
        </UiButton>
      </div>
    </div>
  </StateBlock>
</template>

<style scoped>
.notices {
  display: grid;
  gap: var(--space-4);
}

p {
  margin: 0;
  overflow-wrap: anywhere;
}

.muted {
  font-size: var(--text-sm);
}

fieldset {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1) var(--space-5);
  min-width: 0;
  margin: 0;
  padding: 0;
  border: 0;
}

legend {
  margin-bottom: var(--space-1);
  padding: 0;
  font-weight: var(--weight-semibold);
}

label {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-height: var(--control-h);
}

.state {
  display: grid;
  gap: var(--space-3);
  justify-items: start;
  padding: var(--space-3);
  border-radius: var(--radius-md);
  background: var(--surface-2);
}
</style>
