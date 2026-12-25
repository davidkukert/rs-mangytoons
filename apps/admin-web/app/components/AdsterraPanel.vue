<script setup lang="ts">
import { ADSTERRA, SAVE_ADSTERRA } from '~/graphql/operations'
import { AD_POSITIONS, AD_SOURCES, adsterraErrors, bannerKey, type Adsterra } from '~/utils/ads'

/** Adsterra: where it is on and the banners of each place. */
const api = useApi()
const uid = useId()
const { confirm } = useConfirm()
const { data, pending, error, refresh } = useAsync(async () => (await api.request<{ adsterra: Adsterra }>(ADSTERRA)).adsterra)
const form = reactive<Adsterra>({ site: false, app: false, places: [] })
watch(data, (n) => {
  if (n) Object.assign(form, { site: n.site, app: n.app, places: n.places.map(p => ({ ...p, phoneKey: p.phoneKey ?? '', wideKey: p.wideKey ?? '' })) })
})
const tried = ref(false)
const errors = computed(() => (tried.value ? adsterraErrors(form) : {}))
const saving = ref(false)
const state = computed(() => (data.value?.site && data.value.app ? 'No site e no aplicativo' : data.value?.site ? 'Só no site' : data.value?.app ? 'Só no aplicativo' : 'Desligada'))

async function save() {
  tried.value = true
  if (Object.keys(adsterraErrors(form)).length) return
  const turnsOn = (form.site && !data.value?.site) || (form.app && !data.value?.app)
  if (turnsOn && !await confirm({ title: 'Ligar os anúncios da Adsterra?', message: 'Confirme que a Adsterra autorizou por escrito o banner em iframe (e no aplicativo, se for ligar nele) e bloqueou apostas, conteúdo adulto, bebidas e cigarro na sua conta. Sem isso, a conta pode ser bloqueada, e o site mostraria o que promete não mostrar.', confirmLabel: 'Tenho a autorização, ligar' })) return
  saving.value = true
  const i = { site: form.site, app: form.app, places: form.places.map(p => (p.source === 'OWN' && adsterraErrors({ ...form, places: [{ ...p, source: 'NETWORK' }] })[p.position]
    ? { ...p, phoneKey: null, wideKey: null }
    : { ...p, phoneKey: bannerKey(p.phoneKey), wideKey: bannerKey(p.wideKey) })) }
  if (await withFeedback(() => api.request(SAVE_ADSTERRA, { i }), 'Adsterra salva.')) {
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
      Adsterra
      <UiBadge
        v-if="data"
        :tone="data.site || data.app ? 'ok' : 'neutral'"
      >
        {{ state }}
      </UiBadge>
    </h2>
    <p class="muted">
      Só banners, num quadro separado que não alcança a conta de quem lê. Aparece só para quem aceita e diz ter 18 anos ou mais, nunca para assinantes nem entre as páginas da leitura, e só em obras de classificação livre. O servidor também precisa de <code>ADS_DOMAIN</code> e <code>ADSTERRA_ORIGIN</code>.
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
        <fieldset
          v-for="p in form.places"
          :key="p.position"
        >
          <legend>{{ AD_POSITIONS[p.position] }}</legend>
          <div class="grid-2">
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
            <template v-if="p.source !== 'OWN'">
              <UiField label="Tamanho no celular">
                <template #default="{ id }">
                  <select
                    :id="id"
                    v-model="p.phoneTall"
                    class="input"
                  >
                    <option :value="false">
                      320 × 50
                    </option>
                    <option :value="true">
                      300 × 250
                    </option>
                  </select>
                </template>
              </UiField>
              <UiField
                label="Banner do celular"
                :hint="`Cole o código ${p.phoneTall ? '300x250' : '320x50'} que a Adsterra gera.`"
                :error="errors[p.position]?.phone"
              >
                <UiInput v-model="p.phoneKey" />
              </UiField>
              <UiField
                label="Banner do computador (opcional)"
                hint="O código 728x90. Vazio: usa o do celular."
                :error="errors[p.position]?.wide"
              >
                <UiInput v-model="p.wideKey" />
              </UiField>
            </template>
          </div>
        </fieldset>
        <label class="check">
          <input
            v-model="form.site"
            type="checkbox"
          >
          Usar no site
        </label>
        <label class="check">
          <input
            v-model="form.app"
            type="checkbox"
          >
          Usar no aplicativo
        </label>
        <UiButton
          type="submit"
          variant="primary"
          :loading="saving"
        >
          Salvar Adsterra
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
