<script setup lang="ts">
import { CircleAlert, CircleCheck, Eye, Info } from 'lucide-vue-next'
import { CHAPTER_ACTION, CHAPTER_DETAIL, DELETE_PAGES, GROUP_LIMITS, REORDER_PAGES, UPDATE_CHAPTER, UPLOAD_PAGES, WITHDRAW_CHAPTER } from '~/graphql/operations'
import type { ChapterRow, PageRow } from '~/graphql/types'
import { publishChecks } from '~/utils/reorder'
import type { ChapterReview, GroupLimits } from '~/utils/groups'
import { checkFiles } from '~/utils/upload'

/** A chapter: its data and pages. The team of the site also publishes it; a group changes its drafts and sends them. */
const props = defineProps<{
  workId: string
  chapterId: string
  /** works as this group */
  group?: { id: string, name: string }
}>()
const api = useApi()
const { can } = useSession()
const { confirm } = useConfirm()
const toast = useToast()
const { upload } = useUpload()
const { workId, chapterId } = props

interface Detail { chapter: (ChapterRow & { review: ChapterReview | null, work: { id: string, title: string, slug: string, publicationStatus: string, volumes: { id: string, number: number, title: string }[] } | null, pages: PageRow[] }) | null }
const detail = useAsync(() => api.request<Detail>(CHAPTER_DETAIL, { id: chapterId }))
const chapter = computed(() => detail.data.value?.chapter ?? null)
useHead(() => ({ title: `${chapter.value ? chapterLabel(chapter.value) : 'Capítulo'} — Mangytoons Admin` }))
useTrail(() => [
  ...(props.group ? [{ label: props.group.name, to: `/meu-grupo/${props.group.id}` }] : []),
  { label: chapter.value?.work?.title ?? '', to: props.group ? `/meu-grupo/${props.group.id}/obras/${workId}` : `/obras/${workId}?aba=conteudo` },
  { label: chapter.value ? chapterLabel(chapter.value) : '' },
])

/** what a group sent out of its hands stays as it is */
const editable = computed(() => {
  const c = chapter.value
  if (!c || c.deletedAt) return false
  if (!props.group) return true
  return !waiting.value && (trusted.value || (c.publicationStatus === 'DRAFT' && !c.scheduledAt))
})

// ----- what a group sends -----
const limits = useAsync(async () => (await api.request<{ group: { limits: GroupLimits } }>(GROUP_LIMITS, { id: props.group!.id })).group.limits, { immediate: !!props.group })
const trusted = computed(() => limits.data.value?.trusted ?? false)
const review = computed(() => chapter.value?.publicationStatus === 'DRAFT' ? chapter.value.review : null)
const waiting = computed(() => review.value?.state === 'WAITING')
const sending = ref(false)
async function withdraw() {
  if (!await confirm({ title: 'Retirar da revisão?', message: 'Você pode mudar o capítulo e enviar de novo depois.', confirmLabel: 'Retirar' })) return
  await withFeedback(async () => {
    await api.request(WITHDRAW_CHAPTER, { id: chapterId })
    await detail.refresh()
  }, 'Capítulo retirado da revisão.')
}

const pages = ref<PageRow[]>([])
const savedOrder = ref<string[]>([])
watch(chapter, (c) => {
  if (!c) return
  pages.value = c.pages
  savedOrder.value = c.pages.map(p => p.id)
  form.number = String(c.number)
  form.title = c.title
  form.language = c.language
  form.volumeId = c.volumeId ?? ''
})
function setPages(list: PageRow[]) {
  pages.value = list
  savedOrder.value = list.map(p => p.id)
  if (detail.data.value?.chapter) detail.data.value.chapter.pageCount = list.length
}

// ----- fields -------------------------------------------------------------------
const form = reactive({ number: '', title: '', language: '', volumeId: '' })
const formError = ref<unknown>(null)
async function saveFields() {
  formError.value = null
  try {
    const d = await api.request<{ updateChapter: ChapterRow }>(UPDATE_CHAPTER, {
      id: chapterId,
      i: { number: Number(form.number), title: form.title.trim(), language: form.language.trim(), volumeId: form.volumeId || null },
    })
    Object.assign(detail.data.value!.chapter!, d.updateChapter)
    toast.ok('Capítulo atualizado.')
  }
  catch (e) {
    formError.value = e
  }
}

type Action = 'publishChapter' | 'unpublishChapter' | 'deleteChapter' | 'restoreChapter' | 'unscheduleChapter'
async function act(action: Action, label: string, message?: string, danger = false) {
  if (message && !await confirm({ title: `${label}?`, message, confirmLabel: label, danger })) return
  await withFeedback(async () => {
    const d = await api.request<Record<string, ChapterRow>>(CHAPTER_ACTION(action), { id: chapterId })
    Object.assign(detail.data.value!.chapter!, d[action])
  }, `${label}: concluído.`)
}

const scheduleOpen = ref(false)
function onScheduled(c: ChapterRow) {
  Object.assign(detail.data.value!.chapter!, c)
}

// ----- pages: order, removal, replacement ----------------------------------------
const selected = ref<string[]>([])
const uploading = ref(false)
const busyPages = ref(false)
const dirty = computed(() => orderChanged(pages.value.map(p => p.id), savedOrder.value))
async function saveOrder() {
  await withFeedback(async () => {
    const d = await api.request<{ reorderPages: PageRow[] }>(REORDER_PAGES, { c: chapterId, ids: pages.value.map(p => p.id) })
    setPages(d.reorderPages)
  }, 'Ordem das páginas salva.')
}
function resetOrder() {
  const byId = new Map(pages.value.map(p => [p.id, p]))
  pages.value = savedOrder.value.map(id => byId.get(id)!).filter(Boolean)
}
async function removePages(ids: string[]) {
  const n = ids.length
  if (chapter.value?.scheduledAt && n >= pages.value.length) {
    return toast.error(new Error('O capítulo está agendado e precisa de ao menos uma página. Cancele o agendamento antes de remover todas.'))
  }
  const ok = await confirm({
    title: n === 1 ? 'Remover a página?' : `Remover ${n} páginas?`,
    message: 'As páginas restantes serão renumeradas. As imagens removidas são apagadas do armazenamento após o período de retenção.',
    confirmLabel: 'Remover',
    danger: true,
  })
  if (!ok) return
  await withFeedback(async () => {
    const d = await api.request<{ deletePages: PageRow[] }>(DELETE_PAGES, { c: chapterId, ids })
    setPages(d.deletePages)
    selected.value = selected.value.filter(id => !ids.includes(id))
  }, n === 1 ? 'Página removida.' : 'Páginas removidas.')
}
/** There is no "replace" in the API: send the new image, put it in place of the old one, remove the old one. */
async function replacePage(page: PageRow, file: File) {
  const problem = checkFiles([file])[0]
  if (problem) return toast.error(new Error(`${problem.name}: ${problem.reason}`))
  const position = pages.value.findIndex(p => p.id === page.id) + 1
  busyPages.value = true
  await withFeedback(async () => {
    const up = await upload<{ uploadPages: PageRow[] }>(UPLOAD_PAGES, { c: chapterId, files: [null] }, [{ path: 'variables.files.0', file, name: file.name }])
    const added = up.uploadPages.find(p => !savedOrder.value.includes(p.id))
    if (!added) throw new Error('A nova imagem não voltou na resposta.')
    const ids = savedOrder.value.map(id => (id === page.id ? added.id : id))
    await api.request(REORDER_PAGES, { c: chapterId, ids: [...ids, page.id] })
    const d = await api.request<{ deletePages: PageRow[] }>(DELETE_PAGES, { c: chapterId, ids: [page.id] })
    setPages(d.deletePages)
  }, `Página ${position} substituída.`)
  busyPages.value = false
}
function onUploaded(list: PageRow[]) {
  // keep a new order that was not saved yet; append what arrived
  const known = new Set(pages.value.map(p => p.id))
  const fresh = list.filter(p => !known.has(p.id))
  const byId = new Map(list.map(p => [p.id, p]))
  pages.value = [...pages.value.map(p => byId.get(p.id) ?? p), ...fresh]
  savedOrder.value = list.map(p => p.id)
  if (detail.data.value?.chapter) detail.data.value.chapter.pageCount = list.length
}

// ----- publishing ------------------------------------------------------------------
const fieldsSaved = computed(() => {
  const c = chapter.value
  if (!c) return true
  return form.number.trim() === String(c.number) && form.title.trim() === c.title
    && form.language.trim() === c.language && (form.volumeId || null) === (c.volumeId ?? null)
})
const checks = computed(() => publishChecks({
  pages: pages.value.length,
  orderSaved: !dirty.value,
  uploading: uploading.value,
  fieldsSaved: fieldsSaved.value,
  workPublished: chapter.value?.work?.publicationStatus === 'PUBLISHED',
}))
const blocked = computed(() => checks.value.some(c => c.blocking && !c.ok))

// ----- preview -----------------------------------------------------------------------
const previewOpen = ref(false)
</script>

<template>
  <div>
    <StateBlock
      :pending="detail.pending.value && !chapter"
      :error="detail.error.value"
      :empty="!detail.pending.value && !chapter"
      empty-text="Capítulo não encontrado."
      @retry="detail.refresh"
    >
      <template v-if="chapter">
        <div class="page-head head">
          <div>
            <h1>{{ chapterLabel(chapter) }}</h1>
            <div class="row">
              <PubBadge
                :status="chapter.publicationStatus"
                :deleted="!!chapter.deletedAt"
                :scheduled-at="chapter.scheduledAt"
                :review="review?.state"
                chapter
              />
              <span class="muted">{{ chapter.pageCount }} página(s) · posição {{ chapter.position }}</span>
            </div>
          </div>
          <div class="row">
            <UiButton
              :icon="Eye"
              :disabled="!pages.length"
              @click="previewOpen = true"
            >
              Pré-visualizar
            </UiButton>
            <template v-if="!chapter.deletedAt">
              <template v-if="group && chapter.publicationStatus === 'DRAFT'">
                <UiButton
                  v-if="waiting"
                  @click="withdraw"
                >
                  Retirar da revisão
                </UiButton>
                <UiButton
                  v-if="trusted && chapter.scheduledAt"
                  @click="act('unscheduleChapter', 'Cancelar agendamento', 'O capítulo continua como rascunho e não será publicado sozinho.')"
                >
                  Cancelar agendamento
                </UiButton>
                <UiButton
                  v-if="editable"
                  variant="primary"
                  :disabled="blocked"
                  aria-describedby="checklist"
                  @click="sending = true"
                >
                  {{ trusted ? 'Publicar ou agendar' : 'Enviar para revisão' }}
                </UiButton>
              </template>
              <template v-if="!group && can('works.publish') && chapter.publicationStatus === 'DRAFT'">
                <UiButton
                  v-if="chapter.scheduledAt"
                  @click="act('unscheduleChapter', 'Cancelar agendamento', 'O capítulo continua como rascunho e não será publicado sozinho.')"
                >
                  Cancelar agendamento
                </UiButton>
                <UiButton
                  :disabled="blocked"
                  aria-describedby="checklist"
                  @click="scheduleOpen = true"
                >
                  {{ chapter.scheduledAt ? 'Reagendar' : 'Agendar' }}
                </UiButton>
              </template>
              <UiButton
                v-if="!group && !(waiting && can('groups.manage')) && can('works.publish') && chapter.publicationStatus === 'DRAFT'"
                variant="primary"
                :disabled="blocked"
                aria-describedby="checklist"
                @click="act('publishChapter', 'Publicar', 'O capítulo ficará visível para os leitores (se a obra estiver publicada).' + (chapter.scheduledAt ? ' O agendamento será cancelado.' : ''))"
              >
                Publicar
              </UiButton>
              <UiButton
                v-if="(group ? trusted : can('works.publish')) && chapter.publicationStatus === 'PUBLISHED'"
                @click="act('unpublishChapter', 'Despublicar', 'O capítulo deixará de aparecer para os leitores.')"
              >
                Despublicar
              </UiButton>
              <UiButton
                v-if="editable"
                variant="danger"
                @click="act('deleteChapter', 'Mover para a lixeira', 'O capítulo sairá da obra e poderá ser restaurado depois.' + (chapter.scheduledAt ? ' O agendamento será cancelado.' : ''), true)"
              >
                Lixeira
              </UiButton>
            </template>
            <UiButton
              v-else
              variant="primary"
              @click="act('restoreChapter', 'Restaurar')"
            >
              Restaurar
            </UiButton>
          </div>
        </div>

        <ReviewNote
          v-if="review && review.state !== 'APPROVED'"
          :chapter-id="chapterId"
          :review="review"
          :decide="!group && can('groups.manage') && !chapter.deletedAt"
          @decided="detail.refresh"
        />
        <SubmitDialog
          v-if="group"
          v-model:open="sending"
          :chapters="[chapter]"
          :trusted="trusted"
          @sent="detail.refresh"
        />
        <ScheduleDialog
          v-model:open="scheduleOpen"
          :chapter-id="chapterId"
          :scheduled-at="chapter.scheduledAt"
          @scheduled="onScheduled"
        />

        <div class="layout">
          <div class="main">
            <section
              class="card"
              aria-labelledby="h-paginas"
            >
              <div class="section-head">
                <h2 id="h-paginas">
                  Páginas ({{ pages.length }})
                </h2>
                <div class="row">
                  <template v-if="dirty">
                    <UiButton
                      variant="primary"
                      size="sm"
                      @click="saveOrder"
                    >
                      Salvar ordem
                    </UiButton>
                    <UiButton
                      size="sm"
                      variant="ghost"
                      @click="resetOrder"
                    >
                      Desfazer
                    </UiButton>
                  </template>
                  <UiButton
                    v-if="selected.length"
                    variant="danger"
                    size="sm"
                    :disabled="dirty"
                    @click="removePages(selected)"
                  >
                    Remover {{ selected.length }} selecionada(s)
                  </UiButton>
                </div>
              </div>
              <UiEmptyState
                v-if="!pages.length"
                title="Nenhuma página enviada"
                description="Envie as imagens abaixo; elas entram na ordem dos nomes dos arquivos."
                compact
              />
              <PageGrid
                v-else
                v-model:pages="pages"
                v-model:selected="selected"
                :locked="dirty || busyPages || uploading"
                :readonly="!editable"
                @replace="replacePage"
                @remove="removePages([$event.id])"
              />
            </section>

            <section
              v-if="editable && (group || can('media.upload'))"
              class="card"
              aria-labelledby="h-enviar"
            >
              <h2 id="h-enviar">
                Enviar páginas
              </h2>
              <PageUploader
                v-model:pending="uploading"
                :chapter-id="chapterId"
                @uploaded="onUploaded"
              />
            </section>
          </div>

          <aside class="side">
            <section
              v-if="editable && chapter.publicationStatus === 'DRAFT'"
              class="card"
              aria-labelledby="h-publicar"
            >
              <h2 id="h-publicar">
                {{ group && !trusted ? 'Antes de enviar' : 'Antes de publicar' }}
              </h2>
              <ul
                id="checklist"
                class="checklist"
              >
                <li
                  v-for="c in checks"
                  :key="c.label"
                  :class="c.ok ? 'ok' : c.blocking ? 'todo' : 'note'"
                >
                  <component
                    :is="c.ok ? CircleCheck : c.blocking ? CircleAlert : Info"
                    :size="16"
                    aria-hidden="true"
                  />
                  <span><span class="sr-only">{{ c.ok ? 'Pronto: ' : c.blocking ? 'Pendente: ' : 'Aviso: ' }}</span>{{ c.label }}</span>
                </li>
              </ul>
            </section>

            <section
              class="card"
              aria-labelledby="h-dados"
            >
              <h2 id="h-dados">
                Dados
              </h2>
              <form
                class="fields"
                @submit.prevent="saveFields"
              >
                <div class="field">
                  <label for="num">Número</label>
                  <input
                    id="num"
                    v-model="form.number"
                    class="input"
                    inputmode="decimal"
                    required
                  >
                </div>
                <div class="field">
                  <label for="titulo">Título</label>
                  <input
                    id="titulo"
                    v-model="form.title"
                    class="input"
                    maxlength="300"
                  >
                </div>
                <div class="field">
                  <label for="idioma">Idioma</label>
                  <input
                    id="idioma"
                    v-model="form.language"
                    class="input"
                    maxlength="16"
                  >
                </div>
                <div class="field">
                  <label for="volume">Volume</label>
                  <select
                    id="volume"
                    v-model="form.volumeId"
                    class="input"
                  >
                    <option value="">
                      Nenhum
                    </option>
                    <option
                      v-for="v in chapter.work?.volumes ?? []"
                      :key="v.id"
                      :value="v.id"
                    >
                      Vol. {{ v.number }} {{ v.title }}
                    </option>
                  </select>
                </div>
                <p
                  v-if="formError"
                  class="field-error"
                  role="alert"
                >
                  {{ errorMessage(formError) }}
                </p>
                <UiButton
                  type="submit"
                  :variant="fieldsSaved ? 'secondary' : 'primary'"
                  :disabled="!editable"
                >
                  Salvar
                </UiButton>
              </form>
            </section>
          </aside>
        </div>

        <UiDialog
          v-model:open="previewOpen"
          :title="`Pré-visualização — ${chapterLabel(chapter)}`"
          description="Como no modo vertical do leitor, na ordem atual (mesmo sem salvar)."
          size="lg"
        >
          <div class="strip">
            <img
              v-for="(p, i) in pages"
              :key="p.id"
              :src="p.image.url"
              :alt="`Página ${i + 1}`"
              :width="p.image.width"
              :height="p.image.height"
              loading="lazy"
            >
          </div>
        </UiDialog>
      </template>
    </StateBlock>
  </div>
</template>

<style scoped>
.head {
  align-items: flex-start;
}

.head h1 {
  margin-bottom: var(--space-1);
}

.layout {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 20rem;
  gap: var(--space-5);
  align-items: start;
}

.main,
.side {
  display: grid;
  gap: var(--space-4);
  min-width: 0;
}

.side {
  position: sticky;
  top: calc(var(--admin-topbar-h, 0px) + var(--space-4));
}

.card h2 {
  margin: 0 0 var(--space-3);
}

.section-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  margin-bottom: var(--space-3);
}

.section-head h2 {
  margin: 0;
}

.fields {
  display: grid;
  gap: var(--space-1);
}

.checklist {
  display: grid;
  gap: var(--space-2);
  margin: 0;
  padding: 0;
  list-style: none;
  font-size: var(--text-sm);
}

.checklist li {
  display: flex;
  align-items: flex-start;
  gap: var(--space-2);
}

.checklist svg {
  flex: none;
  margin-top: var(--space-0-5);
}

.checklist .ok svg {
  color: var(--ok);
}

.checklist .todo svg {
  color: var(--danger);
}

.checklist .note svg {
  color: var(--warn);
}

.strip {
  display: grid;
  justify-items: center;
  max-height: 70vh;
  padding: var(--space-3);
  overflow-y: auto;
  border-radius: var(--radius-md);
  background: var(--reader-bg);
}

.strip img {
  display: block;
  width: 100%;
  max-width: 40rem;
  height: auto;
}

@media (width < 1100px) {
  .layout {
    grid-template-columns: minmax(0, 1fr);
  }

  .side {
    position: static;
  }
}
</style>
