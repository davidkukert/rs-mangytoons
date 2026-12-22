<script setup lang="ts">
import { Copy, LogOut } from 'lucide-vue-next'
import { CANCEL_LIST_INVITE, CREATE_LIST_INVITE, REMOVE_LIST_MEMBER } from '~/graphql/operations'
import type { ListMember } from '~/graphql/types'

/** Who edits a list together: the owner invites and removes, the others can leave. */
const open = defineModel<boolean>('open', { default: false })
const members = defineModel<ListMember[]>('members', { required: true })
/** until when the current link works */
const expires = defineModel<string | null>('expires', { required: true })
const props = defineProps<{ id: string, title: string, owner: string | null, mine: boolean }>()
const emit = defineEmits<{ left: [] }>()

const api = useApi()
const toast = useUiToast()
/** only known right after it is created */
const link = ref('')
watch(() => props.id, () => {
  link.value = ''
})
const error = ref('')
const busy = ref<string | null>(null)
async function run(what: string, fn: () => Promise<void>) {
  if (busy.value) return
  busy.value = what
  error.value = ''
  try {
    await fn()
  }
  catch (e) {
    error.value = errorMessage(e)
  }
  finally {
    busy.value = null
  }
}
const create = () => run('create', async () => {
  const { createListInvite: d } = await api.request<{ createListInvite: { token: string, expiresAt: string } }>(CREATE_LIST_INVITE, { id: props.id })
  // after "#": the address the server sees never has it
  link.value = `${window.location.origin}/convite#${d.token}`
  expires.value = d.expiresAt
  await nextTick()
  document.querySelector<HTMLInputElement>('.invite-link input')?.select()
})
const cancel = () => run('cancel', async () => {
  await api.request(CANCEL_LIST_INVITE, { id: props.id })
  link.value = ''
  expires.value = null
  toast.push({ title: 'Link cancelado', tone: 'ok' })
})
async function copy() {
  try {
    await navigator.clipboard.writeText(link.value)
    toast.push({ title: 'Link copiado', description: 'Envie só para quem vai editar a lista com você.', tone: 'ok' })
  }
  catch {
    toast.push({ title: 'Não foi possível copiar', description: 'Selecione o link e copie.', tone: 'warn' })
  }
}
const remove = (m: ListMember) => run(m.id, async () => {
  await api.request(REMOVE_LIST_MEMBER, { id: m.id })
  if (m.me) {
    open.value = false
    emit('left')
    return
  }
  members.value = members.value.filter(x => x.id !== m.id)
  toast.push({ title: `${m.name} saiu da lista`, tone: 'ok' })
})
</script>

<template>
  <UiDialog
    v-model:open="open"
    title="Participantes"
    description="Quem participa pode adicionar, remover e ordenar as obras."
    size="sm"
  >
    <ul aria-label="Participantes da lista">
      <li>
        <span>{{ mine ? 'Você' : owner ?? 'Conta removida' }} <small>criou a lista</small></span>
      </li>
      <li
        v-for="m in members"
        :key="m.id"
      >
        <span>{{ m.name }}<small v-if="m.me"> você</small></span>
        <UiButton
          v-if="mine || m.me"
          size="sm"
          :icon="m.me ? LogOut : undefined"
          :loading="busy === m.id"
          :aria-label="m.me ? undefined : `Remover ${m.name}`"
          @click="remove(m)"
        >
          {{ m.me ? 'Sair da lista' : 'Remover' }}
        </UiButton>
      </li>
    </ul>
    <section
      v-if="mine"
      aria-labelledby="h-convite"
    >
      <h3 id="h-convite">
        Convidar
      </h3>
      <template v-if="link">
        <UiField
          class="invite-link"
          label="Link de convite"
          :hint="`Vale até ${formatDateTime(expires!)}. Copie agora: ele não aparece de novo.`"
        >
          <UiInput
            :model-value="link"
            readonly
          />
        </UiField>
        <UiButton
          variant="primary"
          size="sm"
          :icon="Copy"
          @click="copy"
        >
          Copiar link
        </UiButton>
      </template>
      <p v-else>
        {{ expires ? `Há um link que vale até ${formatDateTime(expires)}. Criar outro cancela esse.` : 'Quem abrir o link e entrar na conta passa a editar a lista. Ele vale por 7 dias.' }}
      </p>
      <div class="buttons">
        <UiButton
          v-if="!link"
          size="sm"
          :loading="busy === 'create'"
          @click="create"
        >
          {{ expires ? 'Criar outro link' : 'Criar link de convite' }}
        </UiButton>
        <UiButton
          v-if="expires"
          size="sm"
          variant="ghost"
          :loading="busy === 'cancel'"
          @click="cancel"
        >
          Cancelar link
        </UiButton>
      </div>
    </section>
    <p
      v-if="error"
      class="field-error"
      role="alert"
    >
      {{ error }}
    </p>
    <template #footer>
      <UiButton
        variant="ghost"
        @click="open = false"
      >
        Fechar
      </UiButton>
    </template>
  </UiDialog>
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
  gap: var(--space-2);
  align-items: center;
  justify-content: space-between;
  min-height: var(--control-h);
}

li span {
  min-width: 0;
  overflow-wrap: anywhere;
}

small,
section p {
  color: var(--muted);
  font-size: var(--text-sm);
}

section {
  display: grid;
  gap: var(--space-3);
  justify-items: start;
  margin-top: var(--space-4);
  padding-top: var(--space-4);
  border-top: var(--border-width) solid var(--border);
}

h3,
section p {
  margin: 0;
}

h3 {
  font-size: var(--text-base);
}

.invite-link {
  width: 100%;
  margin: 0;
}

.buttons {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}
</style>
