<script setup lang="ts">
import { AD_NETWORK, SAVE_AD_NETWORK } from '~/graphql/operations'
import { AD_POSITIONS, AD_SOURCES, networkErrors, type AdNetwork } from '~/utils/ads'

/** Google AdSense: the account and what goes in each place. */
const api = useApi()
const uid = useId()
const { confirm } = useConfirm()
const { data, pending, error, refresh } = useAsync(async () => (await api.request<{ adNetwork: AdNetwork }>(AD_NETWORK)).adNetwork)
const form = reactive<AdNetwork>({ enabled: false, client: '', places: [] })
watch(data, (n) => {
  if (n) Object.assign(form, { enabled: n.enabled, client: n.client ?? '', places: n.places.map(p => ({ ...p, slot: p.slot ?? '' })) })
})
const tried = ref(false)
const errors = computed(() => (tried.value ? networkErrors(form) : { places: {} }))
const saving = ref(false)

async function save() {
  tried.value = true
  const e = networkErrors(form)
  if (e.client || Object.keys(e.places).length) return
  if (form.enabled && !data.value?.enabled && !await confirm({ title: 'Ligar os anúncios do Google?', message: 'O código do Google passa a rodar no início, no catálogo e nas páginas de obras, para quem aceitar. Antes, siga o passo a passo da documentação: bloquear categorias na conta, aprovar os termos e avisar os leitores.', confirmLabel: 'Ligar' })) return
  saving.value = true
  const i = { enabled: form.enabled, client: form.client?.trim() || null, places: form.places.map(p => ({ position: p.position, source: p.source, slot: p.slot?.trim() || null })) }
  if (await withFeedback(() => api.request(SAVE_AD_NETWORK, { i }), 'Rede de anúncios salva.')) {
    tried.value = false
    await refresh()
  }
  saving.value = false
}
</script>

<template>
  <section
    class="card network"
    :aria-labelledby="`${uid}-h`"
  >
    <h2 :id="`${uid}-h`">
      Rede do Google (AdSense)
      <UiBadge
        v-if="data"
        :tone="data.enabled ? 'ok' : 'neutral'"
      >
        {{ data.enabled ? 'Ligada' : 'Desligada' }}
      </UiBadge>
    </h2>
    <p class="muted">
      Só carrega depois que a pessoa aceita, e sempre sem personalização. Quem recusa, e quem usa o aplicativo, vê só os próprios. No site, só uma rede fica ligada por vez. Não entra na leitura, no login, na conta nem no pagamento, e nas obras só entra nas de classificação livre. O servidor do leitor também precisa da variável <code>ADSENSE_CLIENT</code>.
    </p>
    <StateBlock
      :pending="pending && !data"
      :error="data ? null : error"
      @retry="refresh"
    >
      <form
        novalidate
        @submit.prevent="save"
      >
        <UiField
          label="Código da conta"
          hint="Começa com ca-pub- e tem 16 números."
          :error="errors.client"
        >
          <UiInput
            v-model="form.client"
            maxlength="30"
            placeholder="ca-pub-0000000000000000"
          />
        </UiField>
        <fieldset
          v-for="p in form.places"
          :key="p.position"
        >
          <legend>{{ AD_POSITIONS[p.position] }}</legend>
          <p
            v-if="p.position === 'CHAPTER_END'"
            class="hint"
          >
            Só anúncios próprios.
          </p>
          <div
            v-else
            class="grid-2"
          >
            <UiField label="O que aparece">
              <template #default="{ id }">
                <select
                  :id="id"
                  v-model="p.source"
                  class="input"
                >
                  <option
                    v-for="(name, key) in AD_SOURCES"
                    :key="key"
                    :value="key"
                  >
                    {{ name }}
                  </option>
                </select>
              </template>
            </UiField>
            <UiField
              v-if="p.source !== 'OWN'"
              label="Bloco de anúncios"
              hint="O número em data-ad-slot, no código que o AdSense gera."
              :error="errors.places[p.position]"
            >
              <UiInput
                v-model="p.slot"
                inputmode="numeric"
                maxlength="20"
              />
            </UiField>
          </div>
        </fieldset>
        <label class="check">
          <input
            v-model="form.enabled"
            type="checkbox"
          >
          Usar a rede do Google
        </label>
        <UiButton
          type="submit"
          variant="primary"
          :loading="saving"
        >
          Salvar rede
        </UiButton>
      </form>
    </StateBlock>
  </section>
</template>

<style scoped>
.network {
  margin-top: var(--space-6);
}

h2 {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  align-items: center;
  margin: 0;
  font-size: var(--text-lg);
}

.muted {
  max-width: 75ch;
}

form {
  display: grid;
  gap: var(--space-4);
  justify-items: start;
}

form > :not(.check, button) {
  width: 100%;
}

fieldset {
  min-width: 0;
  margin: 0;
  padding: 0;
  border: 0;
}

/* the hint of one field doesn't move the other */
.grid-2 {
  align-items: start;
}

legend {
  padding: 0;
  font-weight: 600;
}

.check {
  display: flex;
  gap: var(--space-2);
  align-items: baseline;
}
</style>
