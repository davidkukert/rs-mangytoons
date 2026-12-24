<script setup lang="ts">
import { Download, Trash2 } from 'lucide-vue-next'
import { DELETE_ACCOUNT, MY_DATA } from '~/graphql/operations'
import { ApiError } from '#web-core/graphql'

/** A copy of everything the site keeps about the person, and leaving for good. */
const api = useApi()
const toast = useUiToast()
const { clear } = useSession()
const { parts } = useSiteParts()

const downloading = ref(false)
async function download() {
  downloading.value = true
  try {
    const { myData } = await api.request<{ myData: unknown }>(MY_DATA, {}, { timeoutMs: 60_000 })
    await saveFile('mangytoons-meus-dados.json', 'application/json', JSON.stringify(myData, null, 2))
  }
  catch (e) {
    toast.push({ title: 'Não foi possível baixar seus dados', description: errorMessage(e), tone: 'danger' })
  }
  finally {
    downloading.value = false
  }
}

const open = ref(false)
const password = ref('')
const error = ref<string | null>(null)
const leaving = ref(false)
watch(open, () => {
  password.value = ''
  error.value = null
})
async function leave() {
  if (leaving.value) return
  error.value = password.value ? null : 'Informe sua senha.'
  if (error.value) return
  leaving.value = true
  try {
    await api.request(DELETE_ACCOUNT, { p: password.value })
    open.value = false
    clear()
    await navigateTo('/')
    toast.push({ title: 'Conta excluída', description: 'Seus dados foram apagados.', tone: 'ok' })
  }
  catch (e) {
    if (e instanceof ApiError && e.fieldError('password')) error.value = 'Senha incorreta.'
    else if (e instanceof ApiError && e.code === 'CONFLICT') error.value = 'Sua conta tem acesso ao painel. Peça para retirarem seu cargo antes.'
    else error.value = errorMessage(e)
  }
  finally {
    leaving.value = false
  }
}
</script>

<template>
  <p class="muted">
    Baixe uma cópia de tudo o que guardamos sobre você, ou exclua sua conta. Saiba o que guardamos e por quê na <NuxtLink
      to="/privacidade"
    >política de privacidade</NuxtLink>.
  </p>
  <div class="actions">
    <UiButton
      :icon="Download"
      :loading="downloading"
      @click="download"
    >
      Baixar meus dados
    </UiButton>
    <UiButton
      variant="danger"
      :icon="Trash2"
      @click="open = true"
    >
      Excluir minha conta
    </UiButton>
  </div>

  <UiDialog
    v-model:open="open"
    title="Excluir sua conta?"
    size="sm"
  >
    <form
      id="excluir-conta"
      novalidate
      @submit.prevent="leave"
    >
      <p>
        Sua biblioteca, listas, comentários, notas e histórico são apagados agora. Não dá para desfazer.
      </p>
      <p v-if="parts.sales">
        <strong>Você perde o que comprou:</strong> os dias de assinatura que faltam, as moedas da carteira e os capítulos liberados. Comprou há menos de 7 dias e quer o dinheiro de volta? Desista da compra em <NuxtLink to="/assinatura">Assinatura</NuxtLink> ou em <NuxtLink to="/moedas">Minhas moedas</NuxtLink> antes de excluir a conta.
      </p>
      <UiField
        id="excluir-senha"
        label="Sua senha"
        :error="error"
      >
        <PasswordInput
          v-model="password"
          aria-required="true"
          autocomplete="current-password"
          @input="error = null"
        />
      </UiField>
    </form>
    <template #footer>
      <UiButton
        variant="ghost"
        @click="open = false"
      >
        Cancelar
      </UiButton>
      <UiButton
        variant="danger-solid"
        type="submit"
        form="excluir-conta"
        :loading="leaving"
      >
        Excluir para sempre
      </UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
p {
  margin: 0;
}

form {
  display: grid;
  gap: var(--space-3);
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}
</style>
