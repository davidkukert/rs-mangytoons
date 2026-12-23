<script setup lang="ts">
import { ApiError } from '#web-core/graphql'
import { AD_GENRES, SAVE_AD } from '~/graphql/operations'
import { AD_CATEGORIES, AD_POSITIONS, adErrors, formFromAd, type AdErrors, type AdRow } from '~/utils/ads'
import { fromLocalInput, timeZoneLabel } from '~/utils/schedule'
import type { UploadItem } from '~/utils/upload'

/** Creates or changes an ad, with the images shown as readers will see them. */
const props = defineProps<{ ad: AdRow | null }>()
const open = defineModel<boolean>('open', { required: true })
const emit = defineEmits<{ saved: [] }>()
const api = useApi()
const toast = useToast()
const { upload } = useUpload()
const uid = useId()

const form = reactive(formFromAd(null))
const image = ref<File | null>(null)
const mobileImage = ref<File | null>(null)
const removeMobile = ref(false)
const tried = ref(false)
const failure = ref<unknown>(null)
const saving = ref(false)
const zone = timeZoneLabel()
const genres = useAsync(async () => (await api.request<{ genres: { id: string, name: string }[] }>(AD_GENRES)).genres)

watch(open, (o) => {
  if (!o) return
  Object.assign(form, formFromAd(props.ad))
  image.value = null
  mobileImage.value = null
  removeMobile.value = false
  tried.value = false
  failure.value = null
})

const errors = computed<AdErrors>(() => {
  const out = tried.value ? adErrors(form, !!image.value || !!props.ad?.image) : {}
  // what only the server sees, such as an image that moves
  if (failure.value instanceof ApiError) {
    for (const f of ['image', 'mobileImage'] as const) {
      if (failure.value.fieldError(f)) out[f] ??= 'A imagem não foi aceita. Confira o tamanho e use uma sem animação.'
    }
  }
  return out
})
const onWorks = computed(() => form.positions.includes('WORK') || form.positions.includes('CHAPTER_END'))

async function save() {
  tried.value = true
  failure.value = null
  if (Object.keys(errors.value).length) {
    await nextTick()
    document.querySelector<HTMLElement>(`#${CSS.escape(uid)}-form [aria-invalid="true"]`)?.focus()
    return
  }
  saving.value = true
  const items: UploadItem[] = []
  if (image.value) items.push({ path: 'variables.i.image', file: image.value, name: image.value.name })
  if (mobileImage.value) items.push({ path: 'variables.i.mobileImage', file: mobileImage.value, name: mobileImage.value.name })
  const variables = {
    id: props.ad?.id ?? null,
    i: {
      advertiser: form.advertiser.trim(),
      category: form.category,
      confirmsAllowed: form.confirmsAllowed,
      altText: form.altText.trim(),
      linkUrl: form.linkUrl.trim(),
      positions: form.positions,
      genreIds: onWorks.value ? form.genreIds : [],
      weight: Number(form.weight),
      startsAt: (fromLocalInput(form.startsAt) ?? new Date()).toISOString(),
      endsAt: fromLocalInput(form.endsAt)?.toISOString() ?? null,
      image: null,
      mobileImage: null,
      removeMobileImage: removeMobile.value,
    },
  }
  try {
    if (items.length) await upload(SAVE_AD, variables, items)
    else await api.request(SAVE_AD, variables)
    toast.ok('Anúncio salvo.')
    open.value = false
    emit('saved')
  }
  catch (e) {
    failure.value = e
  }
  finally {
    saving.value = false
  }
}
</script>

<template>
  <UiDialog
    v-model:open="open"
    :title="ad ? 'Editar anúncio' : 'Novo anúncio'"
    size="lg"
    persistent
  >
    <form
      :id="`${uid}-form`"
      class="form"
      novalidate
      @submit.prevent="save"
    >
      <p
        v-if="failure"
        class="alert alert-error"
        role="alert"
      >
        {{ errors.image || errors.mobileImage ? 'Confira as imagens.' : errorMessage(failure) }}
      </p>
      <div class="grid-2">
        <UiField
          label="Anunciante"
          :error="errors.advertiser"
          required
        >
          <UiInput
            v-model="form.advertiser"
            maxlength="80"
          />
        </UiField>
        <UiField
          label="Categoria"
          :error="errors.category"
          required
        >
          <template #default="{ id, describedBy, invalid }">
            <select
              :id="id"
              v-model="form.category"
              class="input"
              :aria-describedby="describedBy"
              :aria-invalid="invalid"
            >
              <option
                value=""
                disabled
              >
                Escolha
              </option>
              <option
                v-for="(name, key) in AD_CATEGORIES"
                :key="key"
                :value="key"
              >
                {{ name }}
              </option>
            </select>
          </template>
        </UiField>
      </div>
      <AdImageInput
        v-model:file="image"
        :current="ad?.image ?? null"
        :alt="form.altText"
        :error="errors.image"
      />
      <AdImageInput
        v-model:file="mobileImage"
        v-model:removed="removeMobile"
        mobile
        :current="ad?.mobileImage ?? null"
        :alt="form.altText"
        :error="errors.mobileImage"
      />
      <UiField
        label="Texto alternativo"
        hint="O que o anúncio diz, para quem não vê a imagem."
        :error="errors.altText"
        required
      >
        <UiInput
          v-model="form.altText"
          maxlength="200"
        />
      </UiField>
      <UiField
        label="Link"
        hint="https://…"
        :error="errors.linkUrl"
        required
      >
        <UiInput
          v-model="form.linkUrl"
          maxlength="500"
          inputmode="url"
        />
      </UiField>
      <fieldset :aria-describedby="errors.positions ? `${uid}-p` : undefined">
        <legend>Onde aparece</legend>
        <div class="checks">
          <label
            v-for="(name, key) in AD_POSITIONS"
            :key="key"
            class="check"
          >
            <input
              v-model="form.positions"
              type="checkbox"
              :value="key"
              :aria-invalid="!!errors.positions"
            >
            {{ name }}
          </label>
        </div>
        <p
          v-if="errors.positions"
          :id="`${uid}-p`"
          class="error"
        >
          {{ errors.positions }}
        </p>
      </fieldset>
      <div v-if="onWorks && genres.data.value">
        <UiMultiCombobox
          :id="`${uid}-genres`"
          v-model="form.genreIds"
          label="Só em obras destes gêneros"
          noun="gênero"
          :options="genres.data.value"
        />
        <p class="hint">
          Vazio: qualquer obra. Vale na página da obra e no fim do capítulo.
        </p>
      </div>
      <div class="grid-2">
        <UiField
          label="Início"
          hint="Vazio: agora"
          :error="errors.startsAt"
        >
          <UiInput
            v-model="form.startsAt"
            type="datetime-local"
          />
        </UiField>
        <UiField
          label="Fim"
          hint="Vazio: até você pausar"
          :error="errors.endsAt"
        >
          <UiInput
            v-model="form.endsAt"
            type="datetime-local"
          />
        </UiField>
        <UiField
          label="Peso"
          hint="Um anúncio de peso 4 aparece o dobro de um de peso 2."
        >
          <template #default="{ id, describedBy }">
            <select
              :id="id"
              v-model="form.weight"
              class="input"
              :aria-describedby="describedBy"
            >
              <option
                v-for="n in 10"
                :key="n"
                :value="String(n)"
              >
                {{ n }}
              </option>
            </select>
          </template>
        </UiField>
      </div>
      <p class="hint">
        Fuso horário: {{ zone }}
      </p>
      <div class="confirm">
        <label class="check">
          <input
            v-model="form.confirmsAllowed"
            type="checkbox"
            :aria-invalid="!!errors.confirmsAllowed"
            :aria-describedby="errors.confirmsAllowed ? `${uid}-c` : undefined"
          >
          Confirmo que o anúncio não é de apostas, bebidas alcoólicas, cigarro ou conteúdo adulto.
        </label>
        <p
          v-if="errors.confirmsAllowed"
          :id="`${uid}-c`"
          class="error"
        >
          {{ errors.confirmsAllowed }}
        </p>
        <p class="hint">
          Menores de idade podem usar o site. O sistema não analisa a imagem: a confirmação fica na auditoria.
        </p>
      </div>
    </form>
    <template #footer>
      <UiButton @click="open = false">
        Cancelar
      </UiButton>
      <UiButton
        variant="primary"
        type="submit"
        :form="`${uid}-form`"
        :loading="saving"
      >
        Salvar
      </UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.form {
  display: grid;
  gap: var(--space-4);
}

fieldset {
  min-width: 0;
  margin: 0;
  padding: 0;
  border: 0;
}

legend {
  margin-bottom: var(--space-2);
  padding: 0;
  font-weight: 600;
  font-size: var(--text-sm);
}

.checks {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2) var(--space-4);
}

.check {
  display: flex;
  gap: var(--space-2);
  align-items: baseline;
}

.confirm {
  padding: var(--space-3);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-md);
}

.error,
.hint {
  margin: var(--space-1) 0 0;
  font-size: var(--text-sm);
}

.error {
  color: var(--danger);
}
</style>
