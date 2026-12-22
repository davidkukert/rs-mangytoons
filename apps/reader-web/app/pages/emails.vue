<script setup lang="ts">
import { CircleCheck, MailCheck, MailX } from 'lucide-vue-next'
import { CONFIRM_EMAIL, UNSUBSCRIBE_EMAILS } from '~/graphql/operations'

/**
 * Where the links of the e-mails lead: confirm the address or stop the daily
 * digest, without signing in. The code comes after "#", out of server logs.
 */
useHead({ title: 'E-mails — Mangytoons' })
const api = useApi()
const route = useRoute()
const link = computed(() => {
  const [action, token] = route.hash.slice(1).split('=')
  return token && (action === 'confirmar' || action === 'sair') ? { action, token } as const : null
})
const TEXT = {
  confirmar: {
    icon: MailCheck,
    title: 'Confirmar e-mail',
    text: 'Este endereço vai receber o resumo diário das suas notificações. Dá para parar quando quiser.',
    button: 'Confirmar',
    done: 'E-mail confirmado',
    doneText: 'O primeiro resumo chega no próximo dia em que houver novidade, por volta das 8h de Brasília.',
  },
  sair: {
    icon: MailX,
    title: 'Parar de receber e-mails',
    text: 'Você não vai mais receber o resumo diário. O sino e o push continuam como estão.',
    button: 'Parar de receber',
    done: 'Pronto, sem mais e-mails',
    doneText: 'Para voltar a receber, ligue o e-mail em “Notificações”, no seu perfil.',
  },
}
const texts = computed(() => link.value && TEXT[link.value.action])

const state = ref<'ask' | 'done' | 'invalid'>('ask')
watch(link, () => {
  state.value = 'ask'
})
const busy = ref(false)
const failed = ref('')
async function go() {
  if (!link.value || busy.value) return
  busy.value = true
  failed.value = ''
  try {
    const { action, token } = link.value
    const d = await api.request<{ ok: boolean }>(action === 'confirmar' ? CONFIRM_EMAIL : UNSUBSCRIBE_EMAILS, { t: token })
    state.value = d.ok ? 'done' : 'invalid'
  }
  catch (e) {
    failed.value = errorMessage(e)
  }
  finally {
    busy.value = false
  }
}
</script>

<template>
  <section class="mail">
    <template v-if="!texts || state === 'invalid'">
      <MailX
        :size="40"
        aria-hidden="true"
      />
      <h1>Este link não vale mais</h1>
      <p>
        Ele pode ter vencido ou sido trocado por um mais novo. Tudo sobre seus avisos fica no perfil, em “Notificações”.
      </p>
      <UiButton to="/perfil#h-avisos">
        Abrir meu perfil
      </UiButton>
    </template>
    <template v-else-if="state === 'done'">
      <CircleCheck
        :size="40"
        aria-hidden="true"
      />
      <h1>{{ texts.done }}</h1>
      <p role="status">
        {{ texts.doneText }}
      </p>
      <UiButton to="/">
        Ir para o início
      </UiButton>
    </template>
    <template v-else>
      <component
        :is="texts.icon"
        :size="40"
        aria-hidden="true"
      />
      <h1>{{ texts.title }}</h1>
      <p>{{ texts.text }}</p>
      <p
        v-if="failed"
        class="field-error"
        role="alert"
      >
        {{ failed }}
      </p>
      <UiButton
        variant="primary"
        :loading="busy"
        @click="go"
      >
        {{ texts.button }}
      </UiButton>
    </template>
  </section>
</template>

<style scoped>
.mail {
  display: grid;
  gap: var(--space-4);
  justify-items: center;
  max-width: 32rem;
  margin: var(--space-8) auto;
  text-align: center;
}

.mail > svg {
  color: var(--accent);
}

h1,
p {
  margin: 0;
}
</style>
