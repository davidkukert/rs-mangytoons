<script setup lang="ts">
import { DownloadCloud } from 'lucide-vue-next'
import { ApiError } from '#web-core/graphql'
import { CREATE_CREATOR, CREATE_TERM, CREATORS, LINK_WORK_SOURCE, TERMS, UNLINK_WORK_SOURCE, WORK_SOURCES } from '~/graphql/operations'
import type { Connection, Creator, Named, Term, WorkFull } from '~/graphql/types'
import { applyDifferences, formFromSource, SOURCE_INFO, SOURCE_LISTS, sourceProblem, type SourceChoice, type SourceLink, type SourceProblem, type SourceSetting } from '~/utils/sources'
import { defaultsForType, formChanged, formFromWork, inputFromForm, MAX_SHARE_DESCRIPTION, sharedLink, WORK_SECTIONS } from '~/utils/work-form'

export interface WorkFormPayload {
  input: Record<string, unknown>
  /** new cover to send after saving */
  cover: File | null
  /** remove the saved cover */
  removeCover: boolean
}

/**
 * Create/edit form of a work, in sections (Informações, Classificação,
 * Créditos, Capa) with a live preview. The save bar appears while there are
 * changes (always, for a new work); leaving with unsaved changes asks first.
 */
const props = defineProps<{
  work?: WorkFull | null
  busy?: boolean
  error?: unknown
  submitLabel: string
  /** may choose or remove the cover */
  coverEditable?: boolean
}>()
const emit = defineEmits<{ submit: [payload: WorkFormPayload] }>()
const api = useApi()
const { can } = useSession()
const { confirm } = useConfirm()
const toast = useToast()

const lists = useAsync(async () => {
  const [t, c] = await Promise.all([
    api.request<{ genres: Term[], categories: Term[], tags: Term[] }>(TERMS, { deleted: false }),
    api.request<{ creators: Connection<Creator> }>(CREATORS, { deleted: false, only: false }),
  ])
  return { genres: t.genres as Named[], categories: t.categories as Named[], tags: t.tags as Named[], creators: c.creators.nodes as Named[] }
})

const isNew = !props.work
const baseline = formFromWork(props.work)
const form = reactive(formFromWork(props.work))
const coverFile = ref<File | null>(null)
const removeCover = ref(false)

// sensible defaults per type for new works
watch(() => form.type, (t) => {
  if (!isNew) return
  Object.assign(form, defaultsForType(t, form.originalLanguage))
})

// ----- data from a public source -----------------------------------------------
const sources = useAsync(async () => (await api.request<{ workSources: SourceSetting[] }>(WORK_SOURCES)).workSources, { immediate: can('works.manage') })
const sourcesOn = computed(() => sources.data.value?.filter(s => s.enabled).map(s => s.source) ?? [])
const importing = ref(false)
/** a new work: it is linked when created */
const origin = ref<SourceLink | null>(null)
/** an existing one: links are saved at once */
const links = ref<SourceLink[]>(props.work?.sources ?? [])
const comparing = ref<SourceLink | null>(null)
function openSources(from: SourceLink | null) {
  comparing.value = from
  importing.value = true
}
async function link(c: SourceChoice): Promise<boolean> {
  const to = { source: c.source, externalId: c.work.externalId, url: c.work.url }
  if (links.value.some(l => l.source === to.source && l.externalId === to.externalId)) return true
  return await withFeedback(async () => {
    const p = (await api.request<{ linkWorkSource: SourceProblem | null }>(LINK_WORK_SOURCE, { w: props.work!.id, l: { source: to.source, externalId: to.externalId } })).linkWorkSource
    if (p) throw new Error(sourceProblem(p, to.source))
    links.value = [...links.value.filter(l => l.source !== to.source), to]
  }, `Obra ligada a ${SOURCE_INFO[to.source].name}.`)
}
async function unlink(l: SourceLink) {
  const { name } = SOURCE_INFO[l.source]
  if (!await confirm({ title: `Remover a ligação com ${name}?`, message: 'Os dados da obra continuam, mas o crédito à fonte some da página dela. Remova só se a obra não usa dados de lá.', confirmLabel: 'Remover', danger: true })) return
  if (await withFeedback(() => api.request(UNLINK_WORK_SOURCE, { w: props.work!.id, s: l.source }), 'Ligação removida.')) links.value = links.value.filter(x => x.source !== l.source)
}
async function applySource(c: SourceChoice) {
  if (props.work) {
    if (!await link(c)) return
    Object.assign(form, applyDifferences(c.work, form, c.fields ?? []))
  }
  else {
    // the type changes other fields when it changes: it goes first
    form.type = c.work.type
    await nextTick()
    Object.assign(form, formFromSource(c.work, form))
    origin.value = { source: c.source, externalId: c.work.externalId, url: c.work.url }
  }
  if (c.cover || isNew) {
    coverFile.value = c.cover
    removeCover.value = false
  }
  // someone who writes and draws is created once
  const people = new Map<string, string>()
  for (const { key, ids } of SOURCE_LISTS) {
    for (const name of c.create[key]) {
      try {
        let id = people.get(name)
        if (key === 'authors' || key === 'artists') {
          if (!id) {
            const d = await api.request<{ createCreator: Creator }>(CREATE_CREATOR, { i: { name } })
            id = d.createCreator.id
            people.set(name, id)
            if (lists.data.value) lists.data.value.creators = [...lists.data.value.creators, d.createCreator]
          }
        }
        else {
          const d = await api.request<{ createTerm: Term }>(CREATE_TERM, { k: TERM_KIND[key], i: { name } })
          id = d.createTerm.id
          if (lists.data.value) lists.data.value[key] = [...lists.data.value[key], d.createTerm]
        }
        form[ids] = [...form[ids], id]
      }
      catch (e) {
        toast.error(new Error(`“${name}” não foi criado: ${errorMessage(e)}`))
      }
    }
  }
  if (isNew) toast.ok('Formulário preenchido. Confira antes de criar a obra.')
  else if (dirty.value) toast.ok('Dados no formulário. Confira e salve.')
}

const dirty = computed(() => formChanged(form, baseline) || !!coverFile.value || removeCover.value)
const fieldError = (f: string) => (props.error instanceof ApiError ? props.error.fieldError(f) : undefined)
const fieldErrors = computed(() => props.error instanceof ApiError && props.error.fields.length > 0)

function submit() {
  const source = origin.value ? { source: origin.value.source, externalId: origin.value.externalId } : undefined
  emit('submit', { input: { ...inputFromForm(form), ...(source && { source }) }, cover: coverFile.value, removeCover: removeCover.value })
}
function discard() {
  Object.assign(form, formFromWork(props.work))
  coverFile.value = null
  removeCover.value = false
}

// ----- quick creation of terms and creators -------------------------------------
const canCreateTerms = computed(() => can('taxonomy.manage'))
const creating = ref<string | null>(null)
type TermKey = 'genres' | 'categories' | 'tags'
const TERM_KIND: Record<TermKey, string> = { genres: 'GENRE', categories: 'CATEGORY', tags: 'TAG' }
async function createTerm(key: TermKey, ids: 'genreIds' | 'categoryIds' | 'tagIds', name: string) {
  creating.value = key
  try {
    const d = await api.request<{ createTerm: Term }>(CREATE_TERM, { k: TERM_KIND[key], i: { name } })
    lists.data.value![key] = [...lists.data.value![key], d.createTerm]
    form[ids] = [...form[ids], d.createTerm.id]
    toast.ok(`“${d.createTerm.name}” criado.`)
  }
  catch (e) {
    toast.error(e)
  }
  finally {
    creating.value = null
  }
}
async function createCreator(ids: 'authorIds' | 'artistIds', name: string) {
  creating.value = ids
  try {
    const d = await api.request<{ createCreator: Creator }>(CREATE_CREATOR, { i: { name } })
    lists.data.value!.creators = [...lists.data.value!.creators, d.createCreator]
    form[ids] = [...form[ids], d.createCreator.id]
    toast.ok(`“${d.createCreator.name}” criado.`)
  }
  catch (e) {
    toast.error(e)
  }
  finally {
    creating.value = null
  }
}

// ----- preview ---------------------------------------------------------------------
const previewCover = ref<string | null>(null)
watch(coverFile, (f, _, onCleanup) => {
  if (!f || !canPreview(f)) {
    previewCover.value = null
    return
  }
  const url = URL.createObjectURL(f)
  previewCover.value = url
  onCleanup(() => URL.revokeObjectURL(url))
})
const shownCover = computed(() => previewCover.value ?? (removeCover.value || coverFile.value ? null : props.work?.cover?.url ?? null))
const genreNames = computed(() => {
  const all = lists.data.value?.genres ?? []
  return form.genreIds.map(id => all.find(g => g.id === id)?.name).filter((n): n is string => !!n)
})

// ----- leaving with unsaved changes ------------------------------------------------
async function allowLeave() {
  // a successful save navigates while still busy
  if (!dirty.value || props.busy) return true
  return confirm({
    title: 'Descartar alterações?',
    message: 'Há alterações nesta obra que ainda não foram salvas.',
    confirmLabel: 'Descartar',
    danger: true,
  })
}
onBeforeRouteLeave(allowLeave)
onBeforeRouteUpdate(allowLeave)
function onBeforeUnload(e: BeforeUnloadEvent) {
  if (dirty.value) e.preventDefault()
}
onMounted(() => window.addEventListener('beforeunload', onBeforeUnload))
onBeforeUnmount(() => window.removeEventListener('beforeunload', onBeforeUnload))
</script>

<template>
  <div class="work-editor">
    <form
      id="work-form"
      class="work-form"
      novalidate
      @submit.prevent="submit"
    >
      <nav
        class="sections"
        aria-label="Seções do formulário"
      >
        <a
          v-for="s in WORK_SECTIONS"
          :key="s.id"
          :href="`#${s.id}`"
        >{{ s.label }}</a>
      </nav>

      <div
        v-if="sourcesOn.length || links.length"
        class="card from-source"
      >
        <p v-if="origin">
          Dados de <a
            :href="origin.url"
            target="_blank"
            rel="noopener noreferrer"
          >{{ SOURCE_INFO[origin.source].name }}<span class="sr-only"> (abre em outra aba)</span></a>. Confira tudo, principalmente a classificação indicativa e a sinopse.
        </p>
        <ul
          v-else-if="links.length"
          aria-label="Fontes desta obra"
        >
          <li
            v-for="l in links"
            :key="l.source"
          >
            <span>Dados de <a
              :href="l.url"
              target="_blank"
              rel="noopener noreferrer"
            >{{ SOURCE_INFO[l.source].name }}<span class="sr-only"> (abre em outra aba)</span></a></span>
            <UiButton
              v-if="sourcesOn.includes(l.source)"
              size="sm"
              :aria-label="`Comparar com ${SOURCE_INFO[l.source].name}`"
              @click="openSources(l)"
            >
              Comparar
            </UiButton>
            <UiButton
              size="sm"
              variant="ghost"
              :aria-label="`Remover a ligação com ${SOURCE_INFO[l.source].name}`"
              @click="unlink(l)"
            >
              Remover
            </UiButton>
          </li>
        </ul>
        <p v-else-if="work">
          Ligue a obra a uma base pública para comparar e atualizar os dados.
        </p>
        <p v-else>
          Preencha a partir de uma base pública e só confira o resultado.
        </p>
        <UiButton
          v-if="sourcesOn.length"
          :icon="DownloadCloud"
          @click="openSources(null)"
        >
          Buscar dados
        </UiButton>
        <SourceDialog
          v-if="sourcesOn.length"
          v-model:open="importing"
          :sources="sourcesOn"
          :can-create="canCreateTerms"
          :can-cover="!!coverEditable"
          :replaces="dirty"
          :apply="applySource"
          :current="work ? { id: work.id, form } : null"
          :start="comparing"
        />
      </div>

      <div
        v-if="error && !fieldErrors"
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

      <section
        id="informacoes"
        class="card section"
        aria-labelledby="h-informacoes"
      >
        <h2 id="h-informacoes">
          Informações
        </h2>
        <div class="grid-2">
          <div class="field">
            <label for="titulo">Título *</label>
            <input
              id="titulo"
              v-model="form.title"
              class="input"
              aria-required="true"
              maxlength="300"
              :aria-invalid="!!fieldError('title')"
              :aria-describedby="fieldError('title') ? 'titulo-erro' : undefined"
            >
            <span
              id="titulo-erro"
              class="field-error"
            >{{ fieldError('title') }}</span>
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
            @change="form.synopsisUntranslated = false"
          />
          <span class="field-error">{{ fieldError('synopsis') }}</span>
          <label
            v-if="form.synopsisUntranslated || work?.synopsisUntranslated || origin"
            class="untranslated"
          >
            <input
              v-model="form.synopsisUntranslated"
              type="checkbox"
            >
            Falta traduzir a sinopse
          </label>
        </div>
      </section>

      <section
        id="classificacao"
        class="card section"
        aria-labelledby="h-classificacao"
      >
        <h2 id="h-classificacao">
          Classificação
        </h2>
        <div class="grid-3">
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
            <label for="classificacao-etaria">Classificação indicativa</label>
            <select
              id="classificacao-etaria"
              v-model="form.contentRating"
              :aria-describedby="form.contentRating === 'MATURE' ? 'classificacao-dica' : undefined"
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
            <p
              v-if="form.contentRating === 'MATURE'"
              id="classificacao-dica"
              class="hint"
            >
              Só vai ao ar enquanto as obras adultas estiverem liberadas em Segurança.
            </p>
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
            class="grid-3"
          >
            <UiMultiCombobox
              id="generos"
              v-model="form.genreIds"
              label="Gêneros"
              noun="gênero"
              :options="lists.data.value.genres"
              :creatable="canCreateTerms"
              :creating="creating === 'genres'"
              @create="createTerm('genres', 'genreIds', $event)"
            />
            <UiMultiCombobox
              id="categorias"
              v-model="form.categoryIds"
              label="Categorias"
              noun="categoria"
              :options="lists.data.value.categories"
              :creatable="canCreateTerms"
              :creating="creating === 'categories'"
              @create="createTerm('categories', 'categoryIds', $event)"
            />
            <UiMultiCombobox
              id="tags"
              v-model="form.tagIds"
              label="Tags"
              noun="tag"
              :options="lists.data.value.tags"
              :creatable="canCreateTerms"
              :creating="creating === 'tags'"
              @create="createTerm('tags', 'tagIds', $event)"
            />
          </div>
        </StateBlock>
        <div>
          <label class="untranslated">
            <input
              v-model="form.showSchedule"
              type="checkbox"
              aria-describedby="agenda-dica"
            >
            Mostrar aos leitores a data dos próximos capítulos
          </label>
          <p
            id="agenda-dica"
            class="hint"
          >
            Os capítulos agendados aparecem na página da obra e no calendário, com número, dia e hora, sem o título.
          </p>
        </div>
      </section>

      <section
        id="creditos"
        class="card section"
        aria-labelledby="h-creditos"
      >
        <h2 id="h-creditos">
          Créditos
        </h2>
        <div
          v-if="lists.data.value"
          class="grid-2"
        >
          <UiMultiCombobox
            id="autores"
            v-model="form.authorIds"
            label="Autoria"
            noun="pessoa"
            :options="lists.data.value.creators"
            :creatable="canCreateTerms"
            :creating="creating === 'authorIds'"
            @create="createCreator('authorIds', $event)"
          />
          <UiMultiCombobox
            id="artistas"
            v-model="form.artistIds"
            label="Arte"
            noun="pessoa"
            :options="lists.data.value.creators"
            :creatable="canCreateTerms"
            :creating="creating === 'artistIds'"
            @create="createCreator('artistIds', $event)"
          />
        </div>
      </section>

      <section
        id="capa"
        class="card section"
        aria-labelledby="h-capa"
      >
        <h2 id="h-capa">
          Capa
        </h2>
        <CoverInput
          v-model:file="coverFile"
          v-model:removed="removeCover"
          :current="work?.cover ?? null"
          :title="form.title"
          :disabled="!coverEditable"
        />
      </section>

      <section
        id="link"
        class="card section"
        aria-labelledby="h-link"
      >
        <h2 id="h-link">
          Link
        </h2>
        <p class="hint">
          Como a obra aparece no Google e quando alguém envia o link dela. Vazios, os campos usam o título e a sinopse.
        </p>
        <UiField
          label="Título do link"
          :error="fieldError('shareTitle')"
        >
          <UiInput
            v-model="form.shareTitle"
            maxlength="100"
            :placeholder="form.title"
          />
        </UiField>
        <UiField
          label="Descrição do link"
          :hint="`${form.shareDescription.length} de ${MAX_SHARE_DESCRIPTION}. O Google costuma mostrar perto de 150.`"
          :error="fieldError('shareDescription')"
        >
          <template #default="{ id, describedBy }">
            <textarea
              :id="id"
              v-model="form.shareDescription"
              class="input"
              rows="3"
              :maxlength="MAX_SHARE_DESCRIPTION"
              :aria-describedby="describedBy"
            />
          </template>
        </UiField>
        <LinkPreview
          :link="sharedLink(form)"
          :cover="shownCover"
        />
      </section>

      <div
        v-if="dirty || isNew"
        class="savebar"
        role="region"
        aria-label="Salvar"
      >
        <span
          class="savebar-status"
          role="status"
        >{{ isNew ? 'Nova obra (rascunho)' : 'Alterações não salvas' }}</span>
        <UiButton
          v-if="isNew"
          variant="ghost"
          to="/obras"
        >
          Cancelar
        </UiButton>
        <UiButton
          v-else
          variant="ghost"
          :disabled="busy"
          @click="discard"
        >
          Descartar
        </UiButton>
        <UiButton
          type="submit"
          variant="primary"
          :loading="busy"
          :disabled="!form.title.trim()"
        >
          {{ submitLabel }}
        </UiButton>
      </div>
    </form>

    <aside class="preview card">
      <WorkPreview
        :title="form.title"
        :synopsis="form.synopsis"
        :type="form.type"
        :status="form.status"
        :content-rating="form.contentRating"
        :reading-direction="form.readingDirection"
        :release-year="form.releaseYear"
        :genres="genreNames"
        :cover="shownCover"
      />
    </aside>
  </div>
</template>

<style scoped>
.work-editor {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 19rem;
  gap: var(--space-5);
  align-items: start;
}

.work-form {
  display: grid;
  gap: var(--space-4);
  min-width: 0;
}

/* section anchors stay under the top bar while the form scrolls */
.sections {
  position: sticky;
  top: var(--admin-topbar-h, 0);
  z-index: var(--z-sticky);
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1);
  padding: var(--space-2) 0;
  background: var(--bg);
}

.sections a {
  padding: var(--space-1) var(--space-3);
  border-radius: var(--radius-full);
  color: var(--muted);
  font-size: var(--text-sm);
  font-weight: var(--weight-medium);
  text-decoration: none;
}

.sections a:hover {
  background: var(--surface-2);
  color: var(--fg);
}

.section {
  scroll-margin-top: calc(var(--admin-topbar-h, 0px) + var(--space-12));
}

.from-source {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
  align-items: center;
  justify-content: space-between;
}

.from-source p {
  flex: 1 1 16rem;
  margin: 0;
}

.from-source ul {
  display: grid;
  flex: 1 1 16rem;
  gap: var(--space-2);
  margin: 0;
  padding: 0;
  list-style: none;
}

.from-source li {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  align-items: center;
}

.untranslated {
  display: inline-flex;
  gap: var(--space-2);
  align-items: center;
  margin-top: var(--space-2);
}

.section h2 {
  margin: 0 0 var(--space-4);
}

.grid-3 {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(12rem, 100%), 1fr));
  gap: 0 var(--space-4);
}

.savebar {
  position: sticky;
  bottom: var(--space-3);
  z-index: var(--z-sticky);
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-end;
  gap: var(--space-2);
  padding: var(--space-3) var(--space-4);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface);
  box-shadow: var(--shadow-lg);
}

.savebar-status {
  margin-right: auto;
  color: var(--muted);
  font-size: var(--text-sm);
  font-weight: var(--weight-medium);
}

.preview {
  position: sticky;
  top: calc(var(--admin-topbar-h, 0px) + var(--space-4));
}

@media (width < 1200px) {
  .work-editor {
    grid-template-columns: minmax(0, 1fr);
  }

  .preview {
    position: static;
  }
}

@media (width < 480px) {
  /* the four sections in a single line */
  .sections {
    justify-content: space-between;
    gap: 0;
  }

  .sections a {
    padding-inline: var(--space-1);
  }

  .savebar-status {
    flex-basis: 100%;
  }

  .savebar > :deep(.btn) {
    flex: 1;
  }
}
</style>
