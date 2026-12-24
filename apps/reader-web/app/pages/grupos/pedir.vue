<script setup lang="ts">
import { MY_GROUP_REQUEST, REQUEST_GROUP } from '~/graphql/operations'

useHead({ title: 'Cadastrar grupo — Mangytoons' })
const api = useApi()
const { signedIn } = useSession()
interface Asked { name: string, status: 'WAITING' | 'ACCEPTED' | 'REFUSED', answer: string, createdAt: string }
const state = useAsync(() => api.request<{ siteParts: { groupRequests: boolean }, myGroupRequest: Asked | null }>(MY_GROUP_REQUEST), { watch: [signedIn] })
const mine = computed(() => state.data.value?.myGroupRequest ?? null)
const open = computed(() => state.data.value?.siteParts.groupRequests ?? false)

const form = reactive({ name: '', link: '', note: '' })
const sending = ref(false)
const error = ref<unknown>(null)
async function send() {
  sending.value = true
  error.value = null
  try {
    const d = await api.request<{ requestGroup: Asked }>(REQUEST_GROUP, { n: form.name, l: form.link, t: form.note })
    state.data.value!.myGroupRequest = d.requestGroup
    window.scrollTo(0, 0)
  }
  catch (e) {
    error.value = e
  }
  sending.value = false
}
</script>

<template>
  <div class="page">
    <h1>Cadastrar um grupo de tradução</h1>
    <StateBlock
      :pending="state.pending.value && !state.data.value"
      :error="state.data.value ? null : state.error.value"
      @retry="state.refresh"
    >
      <div
        v-if="mine"
        class="card"
        role="status"
      >
        <strong>{{ mine.name }}</strong>
        <p v-if="mine.status === 'WAITING'">
          Recebemos seu pedido {{ relativeTime(mine.createdAt) }}. A resposta chega nos seus avisos.
        </p>
        <p v-else-if="mine.status === 'ACCEPTED'">
          Pedido aceito. Veja o grupo no seu <NuxtLink to="/perfil#h-grupos">
            perfil
          </NuxtLink>.
        </p>
        <p v-else>
          Pedido não aceito: {{ mine.answer }}
        </p>
      </div>
      <p v-if="!open">
        O cadastro de grupos está fechado no momento.
      </p>
      <template v-else-if="mine?.status !== 'WAITING'">
        <p>
          Conte quem vocês são. Se o pedido for aceito, você vira líder do grupo e convida a equipe.
          Só publique o que o grupo tem autorização para traduzir.
        </p>
        <UiButton
          v-if="!signedIn"
          variant="primary"
          :to="{ path: '/entrar', query: { next: '/grupos/pedir' } }"
        >
          Entrar para pedir
        </UiButton>
        <form
          v-else
          @submit.prevent="send"
        >
          <UiField
            v-slot="f"
            label="Nome do grupo"
          >
            <input
              :id="f.id"
              v-model="form.name"
              class="input"
              minlength="2"
              maxlength="80"
              required
            >
          </UiField>
          <UiField
            v-slot="f"
            label="Site ou rede social (opcional)"
            hint="Comece com https://"
          >
            <input
              :id="f.id"
              v-model="form.link"
              class="input"
              type="url"
              pattern="https://.+"
              maxlength="300"
              :aria-describedby="f.describedBy"
            >
          </UiField>
          <UiField
            v-slot="f"
            label="Sobre o grupo"
            hint="O que traduzem, de quem têm autorização e quantas pessoas são."
            :error="error ? errorMessage(error) : null"
          >
            <textarea
              :id="f.id"
              v-model="form.note"
              class="input"
              rows="6"
              minlength="10"
              maxlength="1000"
              required
              :aria-describedby="f.describedBy"
              :aria-invalid="f.invalid || undefined"
            />
          </UiField>
          <UiButton
            type="submit"
            variant="primary"
            :loading="sending"
          >
            Enviar pedido
          </UiButton>
        </form>
      </template>
    </StateBlock>
  </div>
</template>

<style scoped>
.page {
  max-width: 40rem;
}

.card {
  margin-bottom: var(--space-4);
  overflow-wrap: anywhere;
}

.card p {
  margin: var(--space-1) 0 0;
}
</style>
