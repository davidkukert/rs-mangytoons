<script setup lang="ts">
import { ApiError } from '#web-core/graphql'
import { BILLING_SETTINGS, SAVE_BILLING_SETTINGS } from '~/graphql/operations'

interface Settings { salesEnabled: boolean, donationsEnabled: boolean, seller: { name: string, document: string, address: string, email: string } }
const api = useApi()
const { confirm } = useConfirm()
const { parts, refresh } = useSiteParts()
const form = reactive({ name: '', document: '', address: '', email: '', salesEnabled: false, donationsEnabled: false })
const saved = useAsync(async () => {
  const s = (await api.request<{ billingSettings: Settings }>(BILLING_SETTINGS)).billingSettings
  Object.assign(form, s.seller, { salesEnabled: s.salesEnabled, donationsEnabled: s.donationsEnabled })
  await refresh()
  return s
})
const busy = ref(false)
const errors = ref<Partial<Record<'document' | 'email', string>>>({})
/** Nothing is required; the server checks the same. */
function check() {
  const digits = form.document.replace(/\D/g, '').length
  errors.value = {
    ...(form.document.trim() && digits !== 11 && digits !== 14 && { document: 'Informe um CPF (11 números) ou CNPJ (14 números), ou deixe vazio.' }),
    ...(form.email.trim() && !form.email.includes('@') && { email: 'Confira o e-mail, ou deixe vazio.' }),
  }
  return !Object.keys(errors.value).length
}
async function save() {
  if (!check()) return
  if (parts.value?.sales && !form.salesEnabled && !await confirm({
    title: 'Desligar assinaturas e moedas?',
    message: 'Elas somem do site, e todos os capítulos publicados ficam grátis enquanto estiverem desligadas. Planos, pacotes, saldos e preços ficam guardados para quando você ligar de novo.',
    confirmLabel: 'Desligar',
  })) return
  busy.value = true
  const i = { salesEnabled: form.salesEnabled, donationsEnabled: form.donationsEnabled, sellerName: form.name, sellerDocument: form.document, sellerAddress: form.address, sellerEmail: form.email }
  try {
    await api.request(SAVE_BILLING_SETTINGS, { i })
    await refresh()
    useToast().ok('Configuração salva.')
  }
  catch (e) {
    if (e instanceof ApiError && e.fieldError('sellerDocument')) errors.value = { document: 'Este número não é válido. Confira os dígitos.' }
    else useToast().error(e)
  }
  busy.value = false
}
</script>

<template>
  <StateBlock
    :pending="saved.pending.value && !saved.data.value"
    :error="saved.data.value ? null : saved.error.value"
    @retry="saved.refresh"
  >
    <form
      class="card seller"
      novalidate
      @submit.prevent="save"
    >
      <h2>O que o site oferece</h2>
      <label class="check">
        <input
          v-model="form.donationsEnabled"
          type="checkbox"
        >
        <span>
          Receber doações
          <span class="muted">Mostra “Apoie o site” no leitor. É só doação: não libere nada em troca. As regras do LivePix são para gorjetas, não para vendas.</span>
        </span>
      </label>
      <p
        v-if="form.donationsEnabled && parts && !parts.canDonate"
        class="note"
      >
        Falta configurar o LivePix no servidor. Até lá, as doações não aparecem no site.
      </p>
      <label class="check">
        <input
          v-model="form.salesEnabled"
          type="checkbox"
        >
        <span>
          Assinaturas, moedas e capítulos pagos
          <span class="muted">Desligado, nada disso aparece no site e todos leem todos os capítulos. Antes da primeira venda real, peça a um advogado para revisar os termos.</span>
        </span>
      </label>
      <p
        v-if="form.salesEnabled && parts && !parts.canCharge"
        class="note"
      >
        Falta configurar o provedor de pagamento no servidor. Até lá, os capítulos pagos ficam fechados e ninguém consegue comprar.
      </p>
      <h2>Contato e quem vende</h2>
      <p class="muted">
        Todos estes dados são opcionais. O que você preencher fica <strong>público</strong> na página da assinatura, na das moedas e nos termos; o que ficar vazio não aparece. A lei do comércio eletrônico (Decreto 7.962/2013) pede que lojas mostrem quem vende: antes de vender, veja com um advogado.
      </p>
      <UiField label="Nome ou razão social">
        <UiInput
          v-model="form.name"
          maxlength="200"
        />
      </UiField>
      <UiField
        label="CPF ou CNPJ"
        :error="errors.document"
      >
        <UiInput
          v-model="form.document"
          maxlength="20"
          inputmode="numeric"
        />
      </UiField>
      <UiField label="Endereço">
        <UiInput
          v-model="form.address"
          maxlength="300"
        />
      </UiField>
      <UiField
        label="E-mail de atendimento"
        :error="errors.email"
      >
        <UiInput
          v-model="form.email"
          type="email"
          maxlength="254"
        />
      </UiField>
      <UiButton
        type="submit"
        variant="primary"
        :loading="busy"
      >
        Salvar
      </UiButton>
    </form>
  </StateBlock>
</template>

<style scoped>
.seller {
  display: grid;
  gap: var(--space-4);
  max-width: 40rem;
}

.seller h2,
.seller p,
.seller :deep(.field) {
  margin: 0;
}

.seller h2 {
  font-size: var(--text-lg);
}

.check {
  display: flex;
  gap: var(--space-2);
  align-items: baseline;
}

.check .muted {
  display: block;
}

.note {
  padding: var(--space-3);
  border-radius: var(--radius-md);
  background: var(--surface-2);
}

.seller > :last-child {
  justify-self: start;
}
</style>
