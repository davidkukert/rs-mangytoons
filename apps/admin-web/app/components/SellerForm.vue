<script setup lang="ts">
import { ApiError } from '#web-core/graphql'
import { BILLING_SETTINGS, SAVE_BILLING_SETTINGS } from '~/graphql/operations'

interface Settings { salesEnabled: boolean, seller: { name: string, document: string, address: string, email: string } }
const api = useApi()
const form = reactive({ name: '', document: '', address: '', email: '', salesEnabled: false })
const saved = useAsync(async () => {
  const s = (await api.request<{ billingSettings: Settings }>(BILLING_SETTINGS)).billingSettings
  Object.assign(form, s.seller, { salesEnabled: s.salesEnabled })
  return s
})
const busy = ref(false)
const errors = ref<Partial<Record<'name' | 'document' | 'address' | 'email', string>>>({})
/** Selling asks for all of it; the server checks the same. */
function check() {
  const digits = form.document.replace(/\D/g, '').length
  errors.value = !form.salesEnabled
    ? {}
    : {
        ...(!form.name.trim() && { name: 'Para vender, informe quem vende.' }),
        ...(digits !== 11 && digits !== 14 && { document: 'Informe um CPF (11 números) ou CNPJ (14 números).' }),
        ...(!form.address.trim() && { address: 'Para vender, informe o endereço.' }),
        ...(!form.email.includes('@') && { email: 'Para vender, informe um e-mail de atendimento.' }),
      }
  return !Object.keys(errors.value).length
}
async function save() {
  if (!check()) return
  busy.value = true
  const i = { salesEnabled: form.salesEnabled, sellerName: form.name, sellerDocument: form.document, sellerAddress: form.address, sellerEmail: form.email }
  try {
    await api.request(SAVE_BILLING_SETTINGS, { i })
    useToast().ok('Configuração salva.')
  }
  catch (e) {
    if (e instanceof ApiError && e.fieldError('sellerDocument')) errors.value = { document: 'Este número não é válido. Confira os dígitos.' }
    else if (e instanceof ApiError && e.code === 'CONFLICT') useToast().error(new Error('Para vender, configure antes o meio de pagamento no servidor.'))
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
      <p class="muted">
        A lei do comércio eletrônico (Decreto 7.962/2013) pede que o site mostre quem vende. Quando estiverem completos, estes dados ficam <strong>públicos</strong> na página da assinatura e nos termos, também como contato para denúncias e privacidade.
      </p>
      <UiField
        label="Nome ou razão social"
        :error="errors.name"
      >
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
      <UiField
        label="Endereço"
        :error="errors.address"
      >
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
      <label class="check">
        <input
          v-model="form.salesEnabled"
          type="checkbox"
        >
        <span>
          Vender assinaturas e moedas
          <span class="muted">Desligar não tira o acesso de quem já pagou. Antes da primeira venda real, peça a um advogado para revisar os termos.</span>
        </span>
      </label>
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

.seller p,
.seller :deep(.field) {
  margin: 0;
}

.check {
  display: flex;
  gap: var(--space-2);
  align-items: baseline;
}

.check .muted {
  display: block;
}

.seller > :last-child {
  justify-self: start;
}
</style>
