<script setup lang="ts">
import { ApiError } from '#web-core/graphql'
import { JOIN_LIST, LIST_INVITATION } from '~/graphql/operations'

/** Accepts the invitation to edit a list. The code comes after "#", so no server log has it. */
useHead({ title: 'Convite — Mangytoons', meta: [{ name: 'referrer', content: 'no-referrer' }] })
const api = useApi()
const route = useRoute()
const toast = useUiToast()
const { signedIn } = useSession()
const token = computed(() => route.hash.slice(1))

interface Invitation { listId: string, title: string, owner: string | null, joined: boolean }
const { data, error, pending, refresh } = useAsync(async () =>
  token.value ? (await api.request<{ listInvitation: Invitation | null }>(LIST_INVITATION, { t: token.value })).listInvitation : null, { watch: [token, signedIn] })

const joining = ref(false)
const failed = ref('')
async function join() {
  if (joining.value) return
  joining.value = true
  failed.value = ''
  try {
    const d = await api.request<{ joinList: { id: string } }>(JOIN_LIST, { t: token.value })
    toast.push({ title: 'Agora você participa da lista', tone: 'ok' })
    await navigateTo(`/listas/${d.joinList.id}`, { replace: true })
  }
  catch (e) {
    const code = e instanceof ApiError ? e.code : ''
    failed.value = code === 'CONFLICT' ? 'Esta lista já tem 20 participantes, que é o limite.' : code === 'NOT_FOUND' ? 'Este convite não vale mais.' : errorMessage(e)
  }
  finally {
    joining.value = false
  }
}
</script>

<template>
  <StateBlock
    :pending="pending && !data"
    :error="error"
    :empty="!pending && !data"
    @retry="refresh"
  >
    <template #empty>
      <h1 class="sr-only">
        Convite inválido
      </h1>
      <UiEmptyState
        title="Este convite não vale mais"
        description="Ele pode ter vencido ou sido cancelado. Peça um link novo a quem criou a lista."
      >
        <UiButton to="/">
          Ir para o início
        </UiButton>
      </UiEmptyState>
    </template>
    <section
      v-if="data"
      class="invitation"
    >
      <p class="eyebrow">
        Convite
      </p>
      <h1>{{ data.title }}</h1>
      <p v-if="data.joined">
        Você já edita esta lista.
      </p>
      <p v-else>
        {{ data.owner ?? 'Alguém' }} convidou você para editar esta lista. Quem participa adiciona, remove e ordena as obras, e vê o nome de exibição dos outros participantes.
      </p>
      <p
        v-if="failed"
        class="field-error"
        role="alert"
      >
        {{ failed }}
      </p>
      <div class="buttons">
        <UiButton
          v-if="data.joined"
          variant="primary"
          :to="`/listas/${data.listId}`"
        >
          Abrir a lista
        </UiButton>
        <UiButton
          v-else-if="!signedIn"
          variant="primary"
          :to="{ path: '/entrar', query: { next: route.fullPath } }"
        >
          Entrar para participar
        </UiButton>
        <UiButton
          v-else
          variant="primary"
          :loading="joining"
          @click="join"
        >
          Participar da lista
        </UiButton>
      </div>
    </section>
  </StateBlock>
</template>

<style scoped>
.invitation {
  max-width: 36rem;
}

h1 {
  margin: var(--space-1) 0 var(--space-3);
  overflow-wrap: anywhere;
}

.buttons {
  margin-top: var(--space-5);
}
</style>
