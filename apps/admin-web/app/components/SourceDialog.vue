<script setup lang="ts">
import { ArrowLeft, ExternalLink, Search } from 'lucide-vue-next'
import { SEARCH_WORK_SOURCE, SOURCE_COVER, SOURCE_WORK } from '~/graphql/operations'
import {
  fileFromBase64, missingNames, SOURCE_INFO, SOURCE_LISTS, sourceProblem,
  type SourceChoice, type SourceHit, type SourceKey, type SourceList, type SourceProblem, type SourceWork,
} from '~/utils/sources'

/**
 * Finds a work in a public catalog and shows what would come. Nothing is
 * saved: `apply` fills in the form, and the person still reviews and saves it.
 */
const open = defineModel<boolean>('open', { default: false })
const props = defineProps<{
  sources: SourceKey[]
  /** may create genres, tags and people */
  canCreate: boolean
  canCover: boolean
  /** the form has something typed */
  replaces: boolean
  apply: (choice: SourceChoice) => Promise<void>
}>()
const api = useApi()
const uid = useId()

const source = ref<SourceKey>(props.sources[0]!)
const text = ref('')
const busy = ref<string | null>(null)
const problem = ref('')
const hits = ref<SourceHit[] | null>(null)
const work = ref<SourceWork | null>(null)
const heading = useTemplateRef<HTMLElement>('heading')

const options = computed(() => props.sources.map(s => ({ value: s, label: SOURCE_INFO[s].name })))
watch(open, (v) => {
  if (!v) return
  problem.value = ''
  work.value = null
  if (!props.sources.includes(source.value)) source.value = props.sources[0]!
})
// results of the other source would be confusing
watch(source, () => {
  hits.value = null
  problem.value = ''
})

async function run(what: string, job: () => Promise<SourceProblem | null>) {
  busy.value = what
  problem.value = ''
  try {
    const p = await job()
    if (p) problem.value = sourceProblem(p, source.value)
  }
  catch (e) {
    problem.value = errorMessage(e)
  }
  finally {
    busy.value = null
  }
}

async function search() {
  if (text.value.trim().length < 2) {
    problem.value = 'Escreva pelo menos duas letras, ou cole o link da obra.'
    return
  }
  await run('search', async () => {
    const r = (await api.request<{ searchWorkSource: { source: SourceKey, hits: SourceHit[], problem: SourceProblem | null } }>(SEARCH_WORK_SOURCE, { s: source.value, t: text.value })).searchWorkSource
    // a link decides the source
    if (r.source !== source.value) {
      source.value = r.source
      await nextTick()
    }
    hits.value = r.problem ? null : r.hits
    return r.problem
  })
}

const create = reactive<Record<SourceList, string[]>>({ genres: [], categories: [], tags: [], authors: [], artists: [] })
const missing = computed(() => (work.value ? missingNames(work.value) : []))
const known = computed(() => SOURCE_LISTS
  .map(l => ({ label: l.label, names: work.value?.[l.key].filter(m => m.id).map(m => m.name) ?? [] }))
  .filter(l => l.names.length))

async function choose(h: SourceHit) {
  await run(h.externalId, async () => {
    const r = (await api.request<{ sourceWork: { work: SourceWork | null, problem: SourceProblem | null } }>(SOURCE_WORK, { s: source.value, i: h.externalId })).sourceWork
    if (!r.work) return r.problem ?? 'NOT_FOUND'
    work.value = r.work
    withCover.value = false
    cover.value = null
    for (const l of SOURCE_LISTS) create[l.key] = []
    // tags are many and seldom all useful: the person picks them
    for (const m of missingNames(r.work)) if (m.key !== 'tags') create[m.key] = [...m.names]
    await nextTick()
    heading.value?.focus()
    return null
  })
}
function back() {
  work.value = null
  problem.value = ''
}

// ----- cover -------------------------------------------------------------------
const withCover = ref(false)
const cover = ref<File | null>(null)
const preview = ref<string | null>(null)
watch(cover, (f, _, onCleanup) => {
  preview.value = f ? URL.createObjectURL(f) : null
  const url = preview.value
  if (url) onCleanup(() => URL.revokeObjectURL(url))
})
watch(withCover, async (on) => {
  if (!on || cover.value || !work.value) return
  const id = work.value.externalId
  await run('cover', async () => {
    const c = (await api.request<{ sourceCover: { contentType: string, base64: string } | null }>(SOURCE_COVER, { s: source.value, i: id })).sourceCover
    if (work.value?.externalId !== id) return null
    if (c) cover.value = fileFromBase64(c.base64, c.contentType)
    else {
      withCover.value = false
      problem.value = 'Não foi possível trazer a capa. Os outros dados continuam prontos.'
    }
    return null
  })
  if (!cover.value) withCover.value = false
})

async function use() {
  if (!work.value) return
  busy.value = 'apply'
  await props.apply({
    source: source.value,
    work: work.value,
    create: { ...create },
    cover: withCover.value ? cover.value : null,
  })
  busy.value = null
  open.value = false
}
</script>

<template>
  <UiDialog
    v-model:open="open"
    title="Buscar dados da obra"
    description="Preenche o formulário a partir de uma base pública. Nada é salvo antes de você conferir."
    size="lg"
    persistent
  >
    <div
      v-if="problem"
      class="alert alert-warn"
      role="alert"
    >
      {{ problem }}
    </div>

    <template v-if="!work">
      <form
        class="search"
        @submit.prevent="search"
      >
        <UiField label="Fonte">
          <UiSelect
            v-model="source"
            :options="options"
          />
        </UiField>
        <UiField label="Nome ou link da obra">
          <UiInput
            v-model="text"
            type="search"
            maxlength="300"
            autocomplete="off"
          />
        </UiField>
        <UiButton
          type="submit"
          variant="primary"
          :icon="Search"
          :loading="busy === 'search'"
        >
          Buscar
        </UiButton>
      </form>
      <p
        class="muted count"
        role="status"
      >
        <template v-if="hits">
          {{ hits.length === 0 ? 'Nada encontrado. Tente outro título, como o original ou o em inglês.' : hits.length === 1 ? '1 obra encontrada' : `${hits.length} obras encontradas` }}
        </template>
      </p>
      <ul
        v-if="hits?.length"
        class="hits"
        aria-label="Obras encontradas"
      >
        <li
          v-for="h in hits"
          :key="h.externalId"
        >
          <div>
            <strong>{{ h.title }}</strong>
            <p class="muted">
              {{ [WORK_TYPE_LABEL[h.type], h.releaseYear, h.status && WORK_STATUS_LABEL[h.status]].filter(Boolean).join(' · ') }}
            </p>
          </div>
          <UiButton
            size="sm"
            :loading="busy === h.externalId"
            :disabled="!!busy"
            @click="choose(h)"
          >
            Escolher<span class="sr-only"> {{ h.title }}</span>
          </UiButton>
        </li>
      </ul>
    </template>

    <div
      v-else
      class="review"
    >
      <h3
        ref="heading"
        tabindex="-1"
      >
        {{ work.title }}
      </h3>
      <p class="muted">
        {{ [WORK_TYPE_LABEL[work.type], work.releaseYear, RATING_LABEL[work.contentRating]].filter(Boolean).join(' · ') }} ·
        <a
          :href="work.url"
          target="_blank"
          rel="noopener noreferrer"
        >ver em {{ SOURCE_INFO[source].name }}
          <ExternalLink
            :size="14"
            aria-hidden="true"
          /><span class="sr-only"> (abre em outra aba)</span></a>
      </p>
      <div
        v-if="work.lookalikes.length"
        class="alert alert-warn"
      >
        <div>
          <strong>{{ work.lookalikes[0]!.isSame ? 'Esta obra já foi importada.' : 'Pode ser que esta obra já exista.' }}</strong>
          <ul class="same">
            <li
              v-for="l in work.lookalikes"
              :key="l.id"
            >
              <a
                :href="`/obras/${l.id}`"
                target="_blank"
              >{{ l.title }}<span class="sr-only"> (abre em outra aba)</span></a>{{ l.isDeleted ? ' (na lixeira)' : '' }}
            </li>
          </ul>
        </div>
      </div>
      <p
        v-if="work.synopsis"
        class="synopsis"
      >
        {{ work.synopsis }}
      </p>
      <dl v-if="known.length">
        <div
          v-for="l in known"
          :key="l.label"
        >
          <dt>{{ l.label }}</dt>
          <dd>{{ l.names.join(', ') }}</dd>
        </div>
      </dl>
      <template v-if="missing.length">
        <h4 :id="`${uid}-missing`">
          Ainda não existem aqui
        </h4>
        <p class="muted">
          {{ canCreate ? 'Marque o que deve ser criado; o resto fica de fora.' : 'Ficam de fora: criar exige a permissão de gerenciar gêneros, tags e criadores.' }}
        </p>
        <fieldset
          v-for="l in missing"
          :key="l.key"
        >
          <legend>{{ l.label }}</legend>
          <label
            v-for="n in l.names"
            :key="n"
            class="check"
          >
            <input
              v-model="create[l.key]"
              type="checkbox"
              :value="n"
              :disabled="!canCreate"
            >
            {{ n }}
          </label>
        </fieldset>
      </template>
      <div
        v-if="work.hasCover && canCover"
        class="cover"
      >
        <div>
          <label class="check">
            <input
              v-model="withCover"
              type="checkbox"
              :disabled="busy === 'cover'"
              :aria-describedby="`${uid}-cover`"
            >
            Importar a capa
          </label>
          <p
            :id="`${uid}-cover`"
            class="muted"
          >
            Use só capas que você tem autorização para publicar: as regras da fonte não dão direito sobre as imagens.
          </p>
        </div>
        <UiSpinner
          v-if="busy === 'cover'"
          label="Trazendo a capa"
        />
        <img
          v-else-if="withCover && preview"
          :src="preview"
          alt="Capa que será importada"
        >
      </div>
    </div>

    <template
      v-if="work"
      #footer
    >
      <p
        v-if="replaces"
        class="muted replaces"
      >
        O que você já digitou será substituído.
      </p>
      <UiButton
        variant="ghost"
        :icon="ArrowLeft"
        :disabled="busy === 'apply'"
        @click="back"
      >
        Voltar
      </UiButton>
      <UiButton
        variant="primary"
        :loading="busy === 'apply'"
        :disabled="!!busy"
        @click="use"
      >
        Preencher o formulário
      </UiButton>
    </template>
  </UiDialog>
</template>

<style scoped>
.search {
  display: grid;
  grid-template-columns: 11rem minmax(0, 1fr) auto;
  gap: 0 var(--space-3);
  align-items: end;
}

.search .btn {
  margin-bottom: var(--space-4);
}

.count {
  margin: 0;
}

.hits {
  margin: 0;
  padding: 0;
  list-style: none;
}

.hits li {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: var(--space-3);
  align-items: center;
  padding: var(--space-2) 0;
  overflow-wrap: anywhere;
}

.hits li + li {
  border-top: var(--border-width) solid var(--border);
}

.hits p,
.review p {
  margin: 0;
}

.review {
  display: grid;
  gap: var(--space-3);
  overflow-wrap: anywhere;
}

.review .alert,
h3,
h4 {
  margin: 0;
}

h3:focus {
  outline: none;
}

.same {
  margin: var(--space-1) 0 0;
  padding-left: var(--space-5);
}

.synopsis {
  max-height: 9rem;
  overflow-y: auto;
  white-space: pre-line;
}

dl {
  display: grid;
  gap: var(--space-1);
  margin: 0;
}

dl > div {
  display: flex;
  flex-wrap: wrap;
  gap: 0 var(--space-2);
}

dt {
  color: var(--muted);
}

dd {
  margin: 0;
}

fieldset {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1) var(--space-4);
  min-width: 0;
  margin: 0;
  padding: 0;
  border: 0;
}

legend {
  padding: 0;
  font-size: var(--text-sm);
  font-weight: var(--weight-semibold);
}

.check {
  display: inline-flex;
  gap: var(--space-2);
  align-items: center;
  min-height: 2rem;
}

.cover {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: var(--space-3);
  align-items: start;
  padding-top: var(--space-3);
  border-top: var(--border-width) solid var(--border);
}

.cover img {
  width: 6rem;
  border-radius: var(--radius-md);
}

.replaces {
  flex: 1 1 100%;
  margin: 0;
}

@media (width < 640px) {
  .search {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
