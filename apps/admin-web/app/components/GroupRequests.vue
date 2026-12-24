<script setup lang="ts">
import { ANSWER_GROUP_REQUEST, GROUP_REQUESTS, OPEN_GROUP_REQUESTS } from '~/graphql/operations'

/** People who ask for a group, and whether the site takes requests now. */
interface Asked { id: string, name: string, link: string | null, note: string, username: string | null, createdAt: string }
const api = useApi()
const { confirm } = useConfirm()
const { refresh: refreshCounts } = usePendingCounts()
const list = useAsync(() => api.request<{ siteParts: { groupRequests: boolean }, groupRequests: Asked[] }>(GROUP_REQUESTS))
const busy = ref(false)
async function toggle(open: boolean) {
  busy.value = true
  const ok = await withFeedback(() => api.request(OPEN_GROUP_REQUESTS, { o: open }), open ? 'Os leitores já podem pedir.' : 'Pedidos fechados.')
  if (ok) list.data.value!.siteParts.groupRequests = open
  else await list.refresh()
  busy.value = false
}
async function answered() {
  await list.refresh()
  void refreshCounts()
}
async function accept(a: Asked) {
  if (!await confirm({ title: `Criar o grupo “${a.name}”?`, message: `@${a.username} será líder do grupo. Depois, libere as obras em que ele trabalha.`, confirmLabel: 'Criar grupo' })) return
  busy.value = true
  await withFeedback(async () => {
    await api.request(ANSWER_GROUP_REQUEST, { id: a.id, y: true, a: '' })
    await answered()
  }, 'Grupo criado.')
  busy.value = false
}
const refusing = ref<Asked | null>(null)
const refuseOpen = computed({
  get: () => !!refusing.value,
  set: (v: boolean) => {
    if (!v) refusing.value = null
  },
})
async function refuse(answer: string) {
  await api.request(ANSWER_GROUP_REQUEST, { id: refusing.value!.id, y: false, a: answer })
  useToast().ok('Pedido respondido.')
  await answered()
}
</script>

<template>
  <section aria-labelledby="h-pedidos">
    <h2 id="h-pedidos">
      Pedidos de cadastro
    </h2>
    <StateBlock
      :pending="list.pending.value && !list.data.value"
      :error="list.data.value ? null : list.error.value"
      @retry="list.refresh"
    >
      <template v-if="list.data.value">
        <label class="check">
          <input
            type="checkbox"
            :checked="list.data.value.siteParts.groupRequests"
            :disabled="busy"
            @change="toggle(($event.target as HTMLInputElement).checked)"
          >
          <span><strong>Receber pedidos</strong><br>Mostra no site o formulário para cadastrar um grupo.</span>
        </label>
        <p
          v-if="!list.data.value.groupRequests.length"
          class="muted"
        >
          Nenhum pedido esperando resposta.
        </p>
        <ul v-else>
          <li
            v-for="a in list.data.value.groupRequests"
            :key="a.id"
            class="card"
          >
            <h3>{{ a.name }}</h3>
            <p class="muted">
              @{{ a.username }} · {{ relativeTime(a.createdAt) }}
            </p>
            <p class="note">
              {{ a.note }}
            </p>
            <p v-if="a.link">
              <a
                :href="a.link"
                target="_blank"
                rel="noopener noreferrer nofollow"
              >{{ a.link }}</a>
            </p>
            <div class="row">
              <UiButton
                size="sm"
                variant="primary"
                :disabled="busy"
                @click="accept(a)"
              >
                Aceitar<span class="sr-only"> {{ a.name }}</span>
              </UiButton>
              <UiButton
                size="sm"
                :disabled="busy"
                @click="refusing = a"
              >
                Recusar<span class="sr-only"> {{ a.name }}</span>
              </UiButton>
            </div>
          </li>
        </ul>
      </template>
    </StateBlock>
    <ReasonDialog
      v-model:open="refuseOpen"
      title="Recusar o pedido"
      label="Motivo"
      hint="A pessoa recebe este texto."
      confirm-label="Recusar"
      :action="refuse"
    />
  </section>
</template>

<style scoped>
section,
ul,
li {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-3);
}

h2,
h3,
p,
ul {
  margin: 0;
}

ul {
  padding: 0;
  list-style: none;
}

li {
  gap: var(--space-2);
  overflow-wrap: anywhere;
}

.note {
  white-space: pre-line;
}

.check {
  display: flex;
  gap: var(--space-2);
  align-items: baseline;
}
</style>
