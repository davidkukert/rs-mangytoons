<script setup lang="ts">
import { ANSWER_GROUP_INVITE, LEAVE_GROUP, MY_GROUPS, SHOW_IN_GROUP } from '~/graphql/operations'

/** Translation groups of the reader: invitations, whether they appear on its page, leaving. Nothing without one. */
interface Membership {
  role: 'LEADER' | 'MEMBER'
  joinedAt: string | null
  shown: boolean
  ready: boolean
  group: { id: string, name: string, status: string }
}
const api = useApi()
const toast = useUiToast()
const list = useAsync(async () => (await api.request<{ me: { groups: Membership[] } | null }>(MY_GROUPS)).me?.groups ?? [])
const box = useTemplateRef<HTMLElement>('box')
watch(list.data, async (l, before) => {
  if (!l?.length || before || useRoute().hash !== '#h-grupos') return
  await nextTick()
  box.value?.scrollIntoView()
})

const busy = ref<string | null>(null)
const leaving = ref<Membership | null>(null)
const leaveOpen = computed({
  get: () => leaving.value !== null,
  set: (v: boolean) => {
    if (!v) leaving.value = null
  },
})
async function send(m: Membership, title: string, query: string, vars: Record<string, unknown>) {
  if (busy.value) return
  busy.value = m.group.id
  try {
    await api.request(query, { id: m.group.id, ...vars })
    toast.push({ title, tone: 'ok' })
    leaving.value = null
    await list.refresh()
    await nextTick()
    box.value?.focus()
  }
  catch (e) {
    toast.push({ title: 'Não foi possível salvar', description: errorMessage(e), tone: 'danger' })
  }
  finally {
    busy.value = null
  }
}
const answer = (m: Membership, a: boolean) => send(m, a ? `Você entrou no grupo ${m.group.name}` : 'Convite recusado', ANSWER_GROUP_INVITE, { a })
const show = (m: Membership) => send(m, m.shown ? 'Seu nome não aparece mais no grupo' : 'Seu nome aparece na página do grupo', SHOW_IN_GROUP, { s: !m.shown })
</script>

<template>
  <section
    v-if="list.data.value?.length"
    ref="box"
    class="card"
    aria-labelledby="h-grupos"
    tabindex="-1"
  >
    <h2 id="h-grupos">
      Grupos de tradução
    </h2>
    <ul>
      <li
        v-for="m in list.data.value"
        :key="m.group.id"
      >
        <div>
          <strong>{{ m.group.name }}</strong>
          <p class="muted">
            <template v-if="!m.joinedAt">
              Convidou você para {{ m.role === 'LEADER' ? 'liderar o grupo' : 'participar' }}.
            </template>
            <template v-else-if="m.group.status !== 'ACTIVE'">
              O grupo não está ativo.
            </template>
            <template v-else-if="!m.ready">
              Você é líder. Ligue a <a href="#h-duas-etapas">verificação em duas etapas</a> para trabalhar no grupo.
            </template>
            <template v-else>
              Você é {{ m.role === 'LEADER' ? 'líder' : 'membro' }}. Os capítulos são enviados pelo painel do site, com esta mesma conta.
            </template>
          </p>
        </div>
        <div class="actions">
          <template v-if="!m.joinedAt">
            <UiButton
              size="sm"
              variant="primary"
              :loading="busy === m.group.id"
              :aria-label="`Aceitar o convite de ${m.group.name}`"
              @click="answer(m, true)"
            >
              Aceitar
            </UiButton>
            <UiButton
              size="sm"
              :disabled="!!busy"
              :aria-label="`Recusar o convite de ${m.group.name}`"
              @click="answer(m, false)"
            >
              Recusar
            </UiButton>
          </template>
          <template v-else>
            <UiButton
              size="sm"
              :loading="busy === m.group.id"
              @click="show(m)"
            >
              {{ m.shown ? 'Ocultar meu nome' : 'Mostrar meu nome' }}<span class="sr-only"> na página de {{ m.group.name }}</span>
            </UiButton>
            <UiButton
              size="sm"
              variant="ghost"
              :aria-label="`Sair do grupo ${m.group.name}`"
              @click="leaving = m"
            >
              Sair
            </UiButton>
          </template>
        </div>
      </li>
    </ul>
    <UiDialog
      v-model:open="leaveOpen"
      :title="`Sair do grupo ${leaving?.group.name ?? ''}?`"
      description="Você perde o acesso aos capítulos do grupo. Para voltar, precisa de outro convite."
      size="sm"
    >
      <template #footer>
        <UiButton
          variant="ghost"
          @click="leaving = null"
        >
          Cancelar
        </UiButton>
        <UiButton
          variant="danger"
          :loading="!!busy"
          @click="send(leaving!, 'Você saiu do grupo', LEAVE_GROUP, {})"
        >
          Sair do grupo
        </UiButton>
      </template>
    </UiDialog>
  </section>
</template>

<style scoped>
ul {
  margin: 0;
  padding: 0;
  list-style: none;
}

li {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
  align-items: center;
  justify-content: space-between;
  padding: var(--space-2) 0;
  overflow-wrap: anywhere;
}

li > div:first-child {
  flex: 1 1 16rem;
}

p {
  margin: 0;
  font-size: var(--text-sm);
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}
</style>
