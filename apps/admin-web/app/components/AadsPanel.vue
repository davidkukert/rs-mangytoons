<script setup lang="ts">
import { AADS, SAVE_AADS } from '~/graphql/operations'
import { AD_POSITIONS, AD_SOURCES, aadsUnit, aadsUnitError, type Aads } from '~/utils/ads'

/** A-ADS: its ad unit, where it is on and what goes in each place. */
const api = useApi()
const uid = useId()
const { confirm } = useConfirm()
const { data, pending, error, refresh } = useAsync(async () => (await api.request<{ aads: Aads }>(AADS)).aads)
const form = reactive<Aads>({ site: false, app: false, unit: '', places: [] })
watch(data, (n) => {
  if (n) Object.assign(form, { ...n, unit: n.unit ?? '', places: n.places.map(p => ({ ...p })) })
})
const tried = ref(false)
const problem = computed(() => (tried.value ? aadsUnitError(form) : undefined))
const saving = ref(false)
const state = computed(() => (data.value?.site && data.value.app ? 'No site e no aplicativo' : data.value?.site ? 'Só no site' : data.value?.app ? 'Só no aplicativo' : 'Desligada'))

async function save() {
  tried.value = true
  if (aadsUnitError(form)) return
  const turnsOn = (form.site && !data.value?.site) || (form.app && !data.value?.app)
  if (turnsOn && !await confirm({ title: 'Ligar os anúncios da A-ADS?', message: 'Confirme que, no bloco da A-ADS, você marcou para não mostrar apostas, conteúdo adulto, bebidas e cigarro. Sem isso, o site mostraria o que promete não mostrar. Para ligar no aplicativo, confirme antes com o suporte deles que pode.', confirmLabel: 'Já bloqueei, ligar' })) return
  saving.value = true
  const i = { site: form.site, app: form.app, unit: aadsUnit(form.unit), places: form.places.map(({ position, source, phoneTall }) => ({ position, source, phoneTall })) }
  if (await withFeedback(() => api.request(SAVE_AADS, { i }), 'A-ADS salva.')) {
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
      A-ADS
      <UiBadge
        v-if="data"
        :tone="data.site || data.app ? 'ok' : 'neutral'"
      >
        {{ state }}
      </UiBadge>
    </h2>
    <p class="muted">
      Só banners, num quadro separado que não alcança a conta de quem lê. Aparece só para quem aceita e diz ter 18 anos ou mais, nunca para assinantes nem entre as páginas da leitura, e só em obras de classificação livre.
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
          label="Bloco de anúncios"
          hint="Cole o código que a A-ADS gera. Um bloco serve para o site todo, em qualquer tamanho."
          :error="problem"
        >
          <UiInput v-model="form.unit" />
        </UiField>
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
            <UiField
              v-if="p.source !== 'OWN'"
              label="Tamanho no celular"
            >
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
          Salvar A-ADS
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
