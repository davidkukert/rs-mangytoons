<script setup lang="ts">
import { CREATORS, TERMS } from '~/graphql/operations'
import type { Connection, Creator, Term, WorkFull } from '~/graphql/types'
import { ApiError } from '#web-core/graphql'

/** Create/edit form for a work. Emits the GraphQL input. */
const props = defineProps<{ work?: WorkFull | null, busy?: boolean, error?: unknown, submitLabel: string }>()
const emit = defineEmits<{ submit: [input: Record<string, unknown>] }>()
const api = useApi()

const lists = useAsync(async () => {
  const [t, c] = await Promise.all([
    api.request<{ genres: Term[], categories: Term[], tags: Term[] }>(TERMS, { deleted: false }),
    api.request<{ creators: Connection<Creator> }>(CREATORS, { deleted: false, only: false }),
  ])
  return { ...t, creators: c.creators.nodes }
})

const w = props.work
const form = reactive({
  title: w?.title ?? '',
  slug: w?.slug ?? '',
  altTitles: w?.altTitles.join('\n') ?? '',
  synopsis: w?.synopsis ?? '',
  type: w?.type ?? 'MANGA',
  status: w?.status ?? 'ONGOING',
  originalLanguage: w?.originalLanguage ?? 'ja',
  originCountry: w?.originCountry ?? '',
  releaseYear: w?.releaseYear ? String(w.releaseYear) : '',
  contentRating: w?.contentRating ?? 'SAFE',
  readingDirection: w?.readingDirection ?? 'RTL',
  genreIds: w?.genres.map(g => g.id) ?? [],
  categoryIds: w?.categories.map(g => g.id) ?? [],
  tagIds: w?.tags.map(g => g.id) ?? [],
  authorIds: w?.authors.map(g => g.id) ?? [],
  artistIds: w?.artists.map(g => g.id) ?? [],
})

// sensible defaults per type for new works
watch(() => form.type, (t) => {
  if (w) return
  form.readingDirection = t === 'MANGA' ? 'RTL' : t === 'MANHWA' || t === 'WEBTOON' ? 'VERTICAL' : 'LTR'
  form.originalLanguage = t === 'MANHWA' ? 'ko' : t === 'MANHUA' ? 'zh' : t === 'MANGA' ? 'ja' : form.originalLanguage
})

const fieldError = (f: string) => (props.error instanceof ApiError ? props.error.fieldError(f) : undefined)

function submit() {
  const year = form.releaseYear.trim()
  emit('submit', {
    title: form.title.trim(),
    slug: form.slug.trim() || undefined,
    altTitles: form.altTitles.split('\n').map(s => s.trim()).filter(Boolean),
    synopsis: form.synopsis,
    type: form.type,
    status: form.status,
    originalLanguage: form.originalLanguage.trim(),
    originCountry: form.originCountry.trim() || null,
    releaseYear: year ? Number(year) : null,
    contentRating: form.contentRating,
    readingDirection: form.readingDirection,
    genreIds: form.genreIds,
    categoryIds: form.categoryIds,
    tagIds: form.tagIds,
    authorIds: form.authorIds,
    artistIds: form.artistIds,
  })
}
</script>

<template>
  <form
    class="work-form"
    @submit.prevent="submit"
  >
    <div
      v-if="error && !(error instanceof ApiError && error.fields.length)"
      class="alert alert-error"
      role="alert"
    >
      {{ errorMessage(error) }}
    </div>
    <div
      v-else-if="error"
      class="alert alert-error"
      role="alert"
    >
      Revise os campos destacados.
    </div>
    <div class="grid-2">
      <div class="field">
        <label for="titulo">Título *</label>
        <input
          id="titulo"
          v-model="form.title"
          class="input"
          required
          maxlength="300"
          :aria-invalid="!!fieldError('title')"
        >
        <span class="field-error">{{ fieldError('title') }}</span>
      </div>
      <div class="field">
        <label for="slug">Slug</label>
        <input
          id="slug"
          v-model="form.slug"
          class="input"
          maxlength="120"
          placeholder="gerado a partir do título"
          :aria-invalid="!!fieldError('slug')"
        >
        <span class="field-error">{{ fieldError('slug') }}</span>
      </div>
    </div>
    <div class="field">
      <label for="alt">Títulos alternativos (um por linha)</label>
      <textarea
        id="alt"
        v-model="form.altTitles"
        class="input"
        rows="2"
      />
      <span class="field-error">{{ fieldError('altTitles') }}</span>
    </div>
    <div class="field">
      <label for="sinopse">Sinopse</label>
      <textarea
        id="sinopse"
        v-model="form.synopsis"
        class="input"
        rows="5"
        maxlength="10000"
      />
      <span class="field-error">{{ fieldError('synopsis') }}</span>
    </div>
    <div class="grid-2">
      <div class="field">
        <label for="tipo">Tipo</label>
        <select
          id="tipo"
          v-model="form.type"
          class="input"
        >
          <option
            v-for="(l, k) in WORK_TYPE_LABEL"
            :key="k"
            :value="k"
          >
            {{ l }}
          </option>
        </select>
      </div>
      <div class="field">
        <label for="situacao">Situação</label>
        <select
          id="situacao"
          v-model="form.status"
          class="input"
        >
          <option
            v-for="(l, k) in WORK_STATUS_LABEL"
            :key="k"
            :value="k"
          >
            {{ l }}
          </option>
        </select>
      </div>
      <div class="field">
        <label for="direcao">Direção de leitura</label>
        <select
          id="direcao"
          v-model="form.readingDirection"
          class="input"
        >
          <option
            v-for="(l, k) in DIRECTION_LABEL"
            :key="k"
            :value="k"
          >
            {{ l }}
          </option>
        </select>
      </div>
      <div class="field">
        <label for="classificacao">Classificação</label>
        <select
          id="classificacao"
          v-model="form.contentRating"
          class="input"
        >
          <option
            v-for="(l, k) in RATING_LABEL"
            :key="k"
            :value="k"
          >
            {{ l }}
          </option>
        </select>
      </div>
      <div class="field">
        <label for="idioma">Idioma original</label>
        <input
          id="idioma"
          v-model="form.originalLanguage"
          class="input"
          maxlength="16"
          :aria-invalid="!!fieldError('originalLanguage')"
        >
        <span class="field-error">{{ fieldError('originalLanguage') }}</span>
      </div>
      <div class="field">
        <label for="pais">País de origem (ISO, ex.: JP)</label>
        <input
          id="pais"
          v-model="form.originCountry"
          class="input"
          maxlength="2"
          :aria-invalid="!!fieldError('originCountry')"
        >
        <span class="field-error">{{ fieldError('originCountry') }}</span>
      </div>
      <div class="field">
        <label for="ano">Ano de lançamento</label>
        <input
          id="ano"
          v-model="form.releaseYear"
          class="input"
          inputmode="numeric"
          maxlength="4"
          :aria-invalid="!!fieldError('releaseYear')"
        >
        <span class="field-error">{{ fieldError('releaseYear') }}</span>
      </div>
    </div>

    <StateBlock
      :pending="lists.pending.value && !lists.data.value"
      :error="lists.error.value"
      @retry="lists.refresh"
    >
      <div
        v-if="lists.data.value"
        class="grid-2"
      >
        <MultiPicker
          id="generos"
          v-model="form.genreIds"
          label="Gêneros"
          :options="lists.data.value.genres"
        />
        <MultiPicker
          id="categorias"
          v-model="form.categoryIds"
          label="Categorias"
          :options="lists.data.value.categories"
        />
        <MultiPicker
          id="tags"
          v-model="form.tagIds"
          label="Tags"
          :options="lists.data.value.tags"
        />
        <MultiPicker
          id="autores"
          v-model="form.authorIds"
          label="Autoria"
          :options="lists.data.value.creators"
        />
        <MultiPicker
          id="artistas"
          v-model="form.artistIds"
          label="Arte"
          :options="lists.data.value.creators"
        />
      </div>
    </StateBlock>

    <button
      class="btn btn-primary"
      :disabled="busy || !form.title.trim()"
    >
      {{ busy ? 'Salvando…' : submitLabel }}
    </button>
  </form>
</template>
