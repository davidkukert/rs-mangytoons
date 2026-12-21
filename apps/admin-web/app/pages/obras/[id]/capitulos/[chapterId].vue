<script setup lang="ts">
import { CHAPTER_ACTION, CHAPTER_DETAIL, DELETE_PAGES, REORDER_PAGES, UPDATE_CHAPTER, UPLOAD_PAGES } from '~/graphql/operations'
import type { ChapterRow, PageRow } from '~/graphql/types'
import { ACCEPT_ATTR, batchFiles, checkFiles, naturalCompare, type FileProblem } from '~/utils/upload'

const api = useApi()
const route = useRoute()
const { can } = useSession()
const { confirm } = useConfirm()
const toast = useToast()
const { upload } = useUpload()
const workId = String(route.params.id)
const chapterId = String(route.params.chapterId)

interface Detail { chapter: (ChapterRow & { work: { id: string, title: string, slug: string, volumes: { id: string, number: number, title: string }[] } | null, pages: PageRow[] }) | null }
const detail = useAsync(() => api.request<Detail>(CHAPTER_DETAIL, { id: chapterId }))
const chapter = computed(() => detail.data.value?.chapter ?? null)
useHead(() => ({ title: `${chapter.value ? chapterLabel(chapter.value) : 'Capítulo'} — Mangytoons Admin` }))
useTrail(() => [
  { label: chapter.value?.work?.title ?? '', to: `/obras/${workId}?aba=conteudo` },
  { label: chapter.value ? chapterLabel(chapter.value) : '' },
])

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

type Action = 'publishChapter' | 'unpublishChapter' | 'deleteChapter' | 'restoreChapter'
async function act(action: Action, label: string, message?: string, danger = false) {
  if (message && !await confirm({ title: `${label}?`, message, confirmLabel: label, danger })) return
  await withFeedback(async () => {
    const d = await api.request<Record<string, ChapterRow>>(CHAPTER_ACTION(action), { id: chapterId })
    Object.assign(detail.data.value!.chapter!, d[action])
  }, `${label}: concluído.`)
}

// ----- upload -------------------------------------------------------------------
const queue = ref<File[]>([])
const problems = ref<FileProblem[]>([])
const progress = ref<{ done: number, total: number, batch: number, batches: number } | null>(null)
const dragging = ref(false)

function addFiles(list: FileList | File[] | null | undefined) {
  if (!list) return
  const files = [...list]
  const bad = checkFiles(files)
  problems.value = bad
  const badNames = new Set(bad.map(b => b.name))
  queue.value = [...queue.value, ...files.filter(f => !badNames.has(f.name))].sort((a, b) => naturalCompare(a.name, b.name))
}
function onPick(e: Event) {
  const input = e.target as HTMLInputElement
  addFiles(input.files)
  input.value = ''
}
function onDrop(e: DragEvent) {
  dragging.value = false
  addFiles(e.dataTransfer?.files)
}
const queueBytes = computed(() => queue.value.reduce((n, f) => n + f.size, 0))

async function sendQueue() {
  const files = queue.value
  if (!files.length) return
  const batches = batchFiles(files)
  const totalBytes = queueBytes.value
  let sentBytes = 0
  progress.value = { done: 0, total: totalBytes, batch: 1, batches: batches.length }
  try {
    for (const [i, batch] of batches.entries()) {
      progress.value.batch = i + 1
      const d = await upload<{ uploadPages: PageRow[] }>(
        UPLOAD_PAGES,
        { c: chapterId, files: batch.map(() => null) },
        batch.map((f, j) => ({ path: `variables.files.${j}`, file: f, name: f.name })),
        (loaded) => {
          if (progress.value) progress.value.done = sentBytes + loaded
        },
      )
      sentBytes += batch.reduce((n, f) => n + f.size, 0)
      setPages(d.uploadPages)
      // drop what was sent so a failure can be retried with the rest
      queue.value = queue.value.slice(batch.length)
    }
    toast.ok(`${files.length} página(s) enviada(s).`)
  }
  catch (e) {
    toast.error(e)
  }
  finally {
    progress.value = null
  }
}

// ----- reorder / delete -----------------------------------------------------------
const selected = ref<string[]>([])
const dirty = computed(() => orderChanged(pages.value.map(p => p.id), savedOrder.value))
function move(from: number, to: number) {
  pages.value = moveItem(pages.value, from, to)
}
let dragFrom = -1
function onDragStart(i: number) {
  dragFrom = i
}
function onDragDrop(i: number) {
  if (dragFrom >= 0 && dragFrom !== i) move(dragFrom, i)
  dragFrom = -1
}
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
async function deleteSelected() {
  const n = selected.value.length
  if (!await confirm({ title: `Remover ${n} página(s)?`, message: 'As páginas restantes serão renumeradas. As imagens removidas são apagadas do armazenamento após o período de retenção.', confirmLabel: 'Remover', danger: true })) return
  await withFeedback(async () => {
    const d = await api.request<{ deletePages: PageRow[] }>(DELETE_PAGES, { c: chapterId, ids: selected.value })
    setPages(d.deletePages)
    selected.value = []
  }, 'Páginas removidas.')
}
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
        <div class="row spread head">
          <div>
            <h1>{{ chapterLabel(chapter) }}</h1>
            <div class="row">
              <PubBadge
                :status="chapter.publicationStatus"
                :deleted="!!chapter.deletedAt"
                chapter
              />
              <span class="muted">{{ chapter.pageCount }} página(s) · posição {{ chapter.position }}</span>
            </div>
          </div>
          <div class="row">
            <template v-if="!chapter.deletedAt">
              <button
                v-if="can('works.publish') && chapter.publicationStatus === 'DRAFT'"
                class="btn btn-primary"
                :disabled="!chapter.pageCount || dirty"
                :title="!chapter.pageCount ? 'Envie páginas antes de publicar' : dirty ? 'Salve a ordem das páginas antes' : ''"
                @click="act('publishChapter', 'Publicar', 'O capítulo ficará visível para os leitores (se a obra estiver publicada).')"
              >
                Publicar
              </button>
              <button
                v-if="can('works.publish') && chapter.publicationStatus === 'PUBLISHED'"
                class="btn"
                @click="act('unpublishChapter', 'Despublicar', 'O capítulo deixará de aparecer para os leitores.')"
              >
                Despublicar
              </button>
              <button
                class="btn btn-danger"
                @click="act('deleteChapter', 'Mover para a lixeira', 'O capítulo sairá da obra e poderá ser restaurado depois.', true)"
              >
                Lixeira
              </button>
            </template>
            <button
              v-else
              class="btn btn-primary"
              @click="act('restoreChapter', 'Restaurar')"
            >
              Restaurar
            </button>
          </div>
        </div>

        <section class="card block">
          <h2>Dados</h2>
          <form
            class="toolbar"
            @submit.prevent="saveFields"
          >
            <div class="field">
              <label for="num">Número</label>
              <input
                id="num"
                v-model="form.number"
                class="input small"
                inputmode="decimal"
                required
              >
            </div>
            <div class="field grow">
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
                class="input small"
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
            <button
              class="btn"
              :disabled="!!chapter.deletedAt"
            >
              Salvar
            </button>
          </form>
          <p
            v-if="formError"
            class="field-error"
            role="alert"
          >
            {{ errorMessage(formError) }}
          </p>
        </section>

        <section
          v-if="can('media.upload') && !chapter.deletedAt"
          class="card block"
        >
          <h2>Enviar páginas</h2>
          <div
            class="drop"
            :class="{ dragging }"
            @dragover.prevent="dragging = true"
            @dragleave="dragging = false"
            @drop.prevent="onDrop"
          >
            <p>Arraste imagens para cá ou</p>
            <label class="btn btn-sm">
              Escolher arquivos
              <input
                class="sr-only"
                type="file"
                multiple
                :accept="ACCEPT_ATTR"
                @change="onPick"
              >
            </label>
            <p class="hint">
              JPEG, PNG, WebP ou GIF, até 20 MB cada. Os arquivos são ordenados pelo nome (001, 002, …) e adicionados ao fim do capítulo.
            </p>
          </div>
          <ul
            v-if="problems.length"
            class="problems"
            role="alert"
          >
            <li
              v-for="p in problems"
              :key="p.name"
              class="field-error"
            >
              {{ p.name }}: {{ p.reason }}
            </li>
          </ul>
          <template v-if="queue.length">
            <p>
              <strong>{{ queue.length }}</strong> arquivo(s) na fila · {{ formatBytes(queueBytes) }}
            </p>
            <ol class="queue">
              <li
                v-for="f in queue"
                :key="f.name + f.size"
              >
                {{ f.name }} <span class="muted">({{ formatBytes(f.size) }})</span>
              </li>
            </ol>
            <div
              v-if="progress"
              class="progress"
            >
              <progress
                :value="progress.done"
                :max="progress.total"
                aria-label="Progresso do envio"
              />
              <span>Lote {{ progress.batch }}/{{ progress.batches }} · {{ Math.round((progress.done / progress.total) * 100) }}%</span>
            </div>
            <div
              v-else
              class="row"
            >
              <button
                class="btn btn-primary"
                @click="sendQueue"
              >
                Enviar {{ queue.length }} página(s)
              </button>
              <button
                class="btn"
                @click="queue = []; problems = []"
              >
                Limpar fila
              </button>
            </div>
          </template>
        </section>

        <section class="block">
          <div class="row spread">
            <h2>Páginas ({{ pages.length }})</h2>
            <div class="row">
              <template v-if="dirty">
                <button
                  class="btn btn-primary"
                  @click="saveOrder"
                >
                  Salvar ordem
                </button>
                <button
                  class="btn"
                  @click="resetOrder"
                >
                  Desfazer
                </button>
              </template>
              <button
                v-if="selected.length"
                class="btn btn-danger"
                :disabled="dirty"
                @click="deleteSelected"
              >
                Remover {{ selected.length }} selecionada(s)
              </button>
            </div>
          </div>
          <p
            v-if="!pages.length"
            class="muted"
          >
            Nenhuma página enviada.
          </p>
          <ol class="pages">
            <li
              v-for="(p, i) in pages"
              :key="p.id"
              draggable="true"
              :class="{ selected: selected.includes(p.id) }"
              @dragstart="onDragStart(i)"
              @dragover.prevent
              @drop.prevent="onDragDrop(i)"
            >
              <img
                :src="p.image.url"
                :alt="`Página ${i + 1}`"
                loading="lazy"
                draggable="false"
              >
              <div class="page-meta">
                <label>
                  <input
                    v-model="selected"
                    type="checkbox"
                    :value="p.id"
                  > {{ i + 1 }}
                </label>
                <span class="hint">{{ p.image.width }}×{{ p.image.height }} · {{ formatBytes(p.image.byteSize) }}</span>
                <span class="row">
                  <button
                    class="btn btn-sm"
                    :disabled="i === 0"
                    :aria-label="`Mover página ${i + 1} para trás`"
                    @click="move(i, i - 1)"
                  >←</button>
                  <button
                    class="btn btn-sm"
                    :disabled="i === pages.length - 1"
                    :aria-label="`Mover página ${i + 1} para frente`"
                    @click="move(i, i + 1)"
                  >→</button>
                </span>
              </div>
            </li>
          </ol>
        </section>
      </template>
    </StateBlock>
  </div>
</template>

<style scoped>
.head {
  align-items: flex-start;
  margin-bottom: 1rem;
}

.head h1 {
  margin-bottom: 0.3rem;
}

.block {
  margin-bottom: 1.25rem;
}

.block h2 {
  margin-top: 0;
}

.grow {
  flex: 1 1 14rem;
}

.small {
  width: 7rem;
}

.drop {
  border: 2px dashed var(--border);
  border-radius: var(--radius-lg);
  padding: 1.25rem;
  text-align: center;
}

.drop.dragging {
  border-color: var(--accent);
  background: var(--surface-2);
}

.problems {
  padding-left: 1.2rem;
}

.queue {
  max-height: 10rem;
  overflow: auto;
  font-size: 0.88rem;
}

.progress {
  display: flex;
  gap: 0.75rem;
  align-items: center;
}

.progress progress {
  flex: 1;
}

.pages {
  list-style: none;
  padding: 0;
  margin: 0;
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
  gap: 0.75rem;
}

.pages li {
  background: var(--surface);
  border: 2px solid var(--border);
  border-radius: var(--radius-md);
  padding: 0.4rem;
  cursor: grab;
}

.pages li.selected {
  border-color: var(--danger);
}

.pages img {
  width: 100%;
  aspect-ratio: 2 / 3;
  object-fit: cover;
  border-radius: var(--radius-sm);
  display: block;
  background: var(--surface-2);
}

.page-meta {
  display: grid;
  gap: 0.2rem;
  margin-top: 0.35rem;
}
</style>
