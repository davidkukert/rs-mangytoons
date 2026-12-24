<script setup lang="ts">
import { CircleAlert, CircleCheck, FileArchive, Info } from 'lucide-vue-next'
import { ApiError } from '#web-core/graphql'
import { CHAPTER_ACTION, CHAPTER_PAGE_COUNT, CREATE_CHAPTER, IMPORT_PAGES, REORDER_CHAPTERS, SCHEDULE_CHAPTER, WORK, WORK_CONTENT } from '~/graphql/operations'
import type { ChapterRow, Connection, Volume, WorkFull } from '~/graphql/types'
import { chapterIssues, chaptersFromArchive, orderAfterImport, parseNumber, scheduleTimes, sortChapters, type ImportChapter } from '~/utils/import'
import { importChapter, type ImportApi, type ImportProgress } from '~/utils/import-runner'
import { defaultSchedule, fromLocalInput, scheduleProblem, timeZoneLabel, toLocalInput } from '~/utils/schedule'
import { readArchive } from '~/utils/zip'

/** Chapters from ZIP or CBZ files. For a group, they are credited to it and stay as drafts. */
const props = defineProps<{ workId: string, group?: { id: string, name: string } }>()
const { workId } = props
const api = useApi()
const { can } = useSession()
const { confirm } = useConfirm()
const { upload } = useUpload()
const toast = useToast()

// ----- the work ---------------------------------------------------------------
interface Content { work: { volumes: Volume[], chapters: Connection<ChapterRow> } | null }
async function loadChapters() {
  const all: ChapterRow[] = []
  let volumes: Volume[] = []
  let after: string | null = null
  do {
    const d: Content = await api.request<Content>(WORK_CONTENT, { id: workId, after })
    if (!d.work) break
    volumes = d.work.volumes.filter(v => !v.deletedAt)
    all.push(...d.work.chapters.nodes.filter(c => !c.deletedAt))
    after = d.work.chapters.pageInfo.hasNextPage ? d.work.chapters.pageInfo.endCursor : null
  } while (after)
  return { chapters: all, volumes }
}
const page = useAsync(async () => {
  const [{ work }, content] = await Promise.all([api.request<{ work: WorkFull | null }>(WORK, { id: workId }), loadChapters()])
  return { work, ...content }
})
const work = computed(() => page.data.value?.work ?? null)
const volumes = computed(() => page.data.value?.volumes ?? [])
useHead(() => ({ title: `Importar capítulos — ${work.value?.title ?? 'Obra'} — Mangytoons Admin` }))
useTrail(() => [
  ...(props.group ? [{ label: props.group.name, to: `/meu-grupo/${props.group.id}` }] : []),
  { label: work.value?.title ?? '', to: props.group ? `/meu-grupo/${props.group.id}/obras/${workId}` : `/obras/${workId}?aba=conteudo` },
  { label: 'Importar capítulos' },
])

// ----- 1. files -----------------------------------------------------------------
type State = 'ready' | 'sending' | 'done' | 'error'
interface Row { chapter: ImportChapter, state: State, sent: number, error: string, progress: ImportProgress, outcome: string }
const rows = ref<Row[]>([])
const language = ref('pt-BR')
const reading = ref(false)
const dragging = ref(false)
const fileProblems = ref<string[]>([])

async function addFiles(list: FileList | null | undefined) {
  if (!list?.length || reading.value || running.value) return
  reading.value = true
  fileProblems.value = []
  const added: ImportChapter[] = []
  for (const file of [...list]) {
    if (!/\.(cbz|zip)$/i.test(file.name)) {
      fileProblems.value.push(`${file.name}: formato não aceito (use ZIP ou CBZ)`)
      continue
    }
    try {
      const found = chaptersFromArchive(file.name, await readArchive(file), { volumes: volumes.value })
      if (found.some(c => c.pages.length)) added.push(...found)
      else fileProblems.value.push(`${file.name}: nenhuma imagem JPEG, PNG, WebP ou GIF${found.some(c => c.ignored.some(p => /\.(cbz|zip)$/i.test(p))) ? ' (há arquivos compactados dentro dele: extraia-os e envie-os diretamente)' : ''}`)
    }
    catch {
      fileProblems.value.push(`${file.name}: não foi possível ler (arquivo corrompido ou não é um ZIP)`)
    }
  }
  // choosing the same file again replaces what has not been sent
  const keys = new Set(added.map(c => c.key))
  const kept = rows.value.filter(r => r.progress.chapterId || !keys.has(r.chapter.key))
  const keptKeys = new Set(kept.map(r => r.chapter.key))
  const byKey = new Map(kept.map(r => [r.chapter.key, r]))
  for (const chapter of added) {
    if (!keptKeys.has(chapter.key)) byKey.set(chapter.key, { chapter, state: 'ready', sent: 0, error: '', progress: { chapterId: null, sent: 0 }, outcome: '' })
  }
  rows.value = sortChapters([...byKey.values()].map(r => r.chapter)).map(c => byKey.get(c.key)!)
  reading.value = false
}
function onPick(e: Event) {
  const input = e.target as HTMLInputElement
  void addFiles(input.files).finally(() => {
    input.value = ''
  })
}
function onDrop(e: DragEvent) {
  dragging.value = false
  void addFiles(e.dataTransfer?.files)
}

// ----- 2. review ------------------------------------------------------------------
const existing = computed(() => {
  const mine = new Set(rows.value.map(r => r.progress.chapterId))
  return new Set((page.data.value?.chapters ?? []).filter(c => c.language === language.value.trim() && !mine.has(c.id)).map(c => c.number))
})
const issues = computed(() => {
  const list = rows.value.map(r => r.chapter)
  return new Map(rows.value.map(r => [r.chapter.key, r.state === 'done' ? [] : chapterIssues(r.chapter, list, existing.value)]))
})
const pending = computed(() => rows.value.filter(r => r.chapter.included && r.state !== 'done'))
const blocked = computed(() => pending.value.filter(r => issues.value.get(r.chapter.key)!.some(i => i.blocking)))
const pendingPages = computed(() => pending.value.reduce((n, r) => n + r.chapter.pages.length, 0))
const pendingBytes = computed(() => pending.value.reduce((n, r) => n + r.chapter.pages.reduce((s, p) => s + p.size, 0), 0))
/** once created, the chapter's data is edited in its own page */
const locked = (r: Row) => running.value || !!r.progress.chapterId

function clear() {
  rows.value = rows.value.filter(r => r.progress.chapterId)
  fileProblems.value = []
}

// ----- 3. import --------------------------------------------------------------------
const running = ref(false)
/** the operator left the page: stop at the next batch */
let left = false
const announcement = ref('')
const runner: ImportApi = {
  create: async t => (await api.request<{ createChapter: ChapterRow }>(CREATE_CHAPTER, {
    w: workId, g: props.group?.id, i: { number: t.number, title: t.title, language: t.language, volumeId: t.volumeId },
  })).createChapter.id,
  findCreated: async t => (await loadChapters()).chapters.find(c =>
    c.number === t.number && c.language === t.language && c.title === t.title && c.publicationStatus === 'DRAFT' && c.pageCount === 0)?.id ?? null,
  pageCount: async (id) => {
    const d = await api.request<{ chapter: { pageCount: number } | null }>(CHAPTER_PAGE_COUNT, { id })
    if (!d.chapter) throw new Error('O capítulo não existe mais.')
    return d.chapter.pageCount
  },
  send: async (id, files, expected, onProgress) => {
    if (left) throw new Error('Importação interrompida.')
    await upload(IMPORT_PAGES, { c: id, files: files.map(() => null), n: expected }, files.map((f, i) => ({ path: `variables.files.${i}`, file: f.blob, name: f.name })), onProgress)
  },
  isTransient: e => e instanceof ApiError && e.isTransient,
  isConflict: e => e instanceof ApiError && e.code === 'CONFLICT',
  wait: ms => new Promise(resolve => setTimeout(resolve, ms)),
}

function importError(e: unknown): string {
  if (e instanceof ApiError) {
    if (e.isTransient) return 'A conexão falhou. O envio continua de onde parou.'
    if (e.code === 'CONFLICT') return 'O capítulo foi alterado ou já existe na obra. Confira-o e tente de novo.'
    if (e.code === 'BAD_USER_INPUT') return `A API recusou uma das imagens ou os dados do capítulo (${e.message}).`
  }
  return errorMessage(e)
}

async function run() {
  if (running.value || !pending.value.length || blocked.value.length) return
  running.value = true
  const queue = sortChapters(pending.value.map(r => r.chapter)).map(c => rows.value.find(r => r.chapter.key === c.key)!)
  let done = 0
  try {
    for (const r of queue) {
      if (left) return
      const c = r.chapter
      r.state = 'sending'
      r.error = ''
      announcement.value = `Enviando o capítulo ${c.number}.`
      try {
        await importChapter(runner, {
          number: parseNumber(c.number)!, title: c.title.trim(), volumeId: c.volumeId || null, language: language.value.trim(),
        }, c.pages, r.progress, (n) => {
          r.sent = n
        })
        r.state = 'done'
        r.outcome = 'Rascunho'
        done++
      }
      catch (e) {
        r.state = 'error'
        r.error = importError(e)
        // without a connection the next ones would fail too: they stay in the queue
        if (runner.isTransient(e)) break
      }
    }
    if (done) await keepOrder()
    if (left) return
  }
  finally {
    running.value = false
  }
  const waiting = pending.value.length
  announcement.value = waiting ? `${done} capítulo(s) importado(s), ${waiting} por enviar.` : 'Importação concluída.'
  if (waiting) toast.error(new Error(announcement.value))
  else toast.ok(announcement.value)
}

/** New chapters enter at the end; keeps a work in ascending order that way. */
async function keepOrder() {
  // the API puts the ones of a group by their number
  if (props.group) return
  try {
    const { chapters } = await loadChapters()
    const order = orderAfterImport(chapters, new Set(rows.value.map(r => r.progress.chapterId!)))
    if (order) await api.request(REORDER_CHAPTERS, { w: workId, ids: order })
  }
  catch {
    toast.error(new Error('Os capítulos foram importados, mas a ordem de leitura não foi ajustada. Confira-a na página da obra.'))
  }
}

// ----- 4. publish ---------------------------------------------------------------------
const imported = computed(() => rows.value.filter(r => r.state === 'done'))
const chosen = ref<string[]>([])
watch(() => imported.value.length, () => {
  chosen.value = imported.value.filter(r => r.outcome === 'Rascunho').map(r => r.chapter.key)
})
const mode = ref<'schedule' | 'now'>('schedule')
const first = ref(toLocalInput(defaultSchedule()))
const everyDays = ref(7)
const publishing = ref(false)
const scheduleError = ref<string | null>(null)
const plan = computed(() => {
  const start = fromLocalInput(first.value)
  const every = Math.min(365, Math.max(0, Math.floor(Number(everyDays.value) || 0)))
  const list = imported.value.filter(r => chosen.value.includes(r.chapter.key))
    .sort((a, b) => parseNumber(a.chapter.number)! - parseNumber(b.chapter.number)!)
  const times = start ? scheduleTimes(start, list.length, every) : []
  return list.map((row, i) => ({ row, at: times[i] ?? null }))
})
async function publish() {
  scheduleError.value = mode.value === 'schedule' ? scheduleProblem(first.value) : null
  if (scheduleError.value || !plan.value.length) return
  const n = plan.value.length
  if (mode.value === 'now' && !await confirm({
    title: `Publicar ${n} capítulo(s)?`,
    message: work.value?.publicationStatus === 'PUBLISHED' ? 'Eles ficarão visíveis para os leitores agora.' : 'A obra ainda não está publicada: os capítulos só aparecem para os leitores depois dela.',
    confirmLabel: 'Publicar',
  })) return
  publishing.value = true
  let failed = 0
  for (const { row, at } of [...plan.value]) {
    const id = row.progress.chapterId!
    try {
      if (mode.value === 'now') {
        await api.request(CHAPTER_ACTION('publishChapter'), { id })
        row.outcome = 'Publicado'
      }
      else {
        const d = await api.request<{ scheduleChapter: ChapterRow }>(SCHEDULE_CHAPTER, { id, at: at!.toISOString() })
        row.outcome = `Agendado para ${formatDateTime(d.scheduleChapter.scheduledAt)}`
      }
      chosen.value = chosen.value.filter(k => k !== row.chapter.key)
    }
    catch (e) {
      failed++
      row.error = errorMessage(e)
    }
  }
  publishing.value = false
  if (failed) toast.error(new Error(`${failed} capítulo(s) continuam como rascunho.`))
  else toast.ok(mode.value === 'now' ? `${n} capítulo(s) publicado(s).` : `${n} capítulo(s) agendado(s).`)
}

// ----- leaving ----------------------------------------------------------------------------
onBeforeRouteLeave(async () => {
  if (!running.value && !pending.value.length) return true
  return confirm({
    title: running.value ? 'Interromper a importação?' : 'Sair sem importar?',
    message: running.value ? 'Os capítulos já enviados continuam como rascunho. O que está sendo enviado pode ficar incompleto.' : 'Os capítulos da lista que não foram enviados serão descartados.',
    confirmLabel: 'Sair',
    danger: true,
  })
})
function onBeforeUnload(e: BeforeUnloadEvent) {
  if (running.value) e.preventDefault()
}
onMounted(() => window.addEventListener('beforeunload', onBeforeUnload))
onBeforeUnmount(() => {
  left = true
  window.removeEventListener('beforeunload', onBeforeUnload)
})
</script>

<template>
  <div class="import">
    <h1>Importar capítulos</h1>
    <p
      class="sr-only"
      aria-live="polite"
    >
      {{ announcement }}
    </p>
    <StateBlock
      :pending="page.pending.value && !work"
      :error="page.error.value"
      :empty="!page.pending.value && (!work || !!work.deletedAt || (!group && (!can('chapters.manage') || !can('media.upload'))))"
      empty-text="A obra não existe, está na lixeira ou você não tem permissão para enviar capítulos."
      @retry="page.refresh"
    >
      <section
        class="card"
        aria-labelledby="h-arquivos"
      >
        <h2 id="h-arquivos">
          Arquivos
        </h2>
        <div
          class="drop"
          :class="{ dragging }"
          @dragover.prevent="dragging = true"
          @dragleave="dragging = false"
          @drop.prevent="onDrop"
        >
          <FileArchive
            :size="24"
            aria-hidden="true"
          />
          <p>Arraste arquivos ZIP ou CBZ para cá ou</p>
          <label class="btn btn-sm">
            Escolher arquivos
            <input
              class="sr-only"
              type="file"
              multiple
              accept=".zip,.cbz"
              :disabled="reading || running"
              @change="onPick"
            >
          </label>
          <p class="hint">
            Cada CBZ é um capítulo. Num ZIP, cada pasta com imagens é um capítulo. As páginas seguem a ordem dos nomes dos arquivos.
          </p>
        </div>
        <p
          v-if="reading"
          role="status"
        >
          Lendo os arquivos…
        </p>
        <div
          v-if="fileProblems.length"
          role="alert"
        >
          <ul class="problems">
            <li
              v-for="p in fileProblems"
              :key="p"
              class="field-error"
            >
              {{ p }}
            </li>
          </ul>
        </div>
      </section>

      <section
        v-if="rows.length"
        class="card"
        aria-labelledby="h-conferir"
      >
        <div class="section-head">
          <h2 id="h-conferir">
            Conferir e importar ({{ rows.length }})
          </h2>
          <div class="field language">
            <label for="imp-lang">Idioma</label>
            <input
              id="imp-lang"
              v-model="language"
              class="input"
              maxlength="16"
              :disabled="running || rows.some(r => r.progress.chapterId)"
            >
          </div>
        </div>
        <div class="table-wrap">
          <table class="table">
            <caption class="sr-only">
              Capítulos encontrados nos arquivos
            </caption>
            <thead>
              <tr>
                <th scope="col">
                  Importar
                </th>
                <th scope="col">
                  Número
                </th>
                <th scope="col">
                  Título
                </th>
                <th scope="col">
                  Volume
                </th>
                <th scope="col">
                  Páginas
                </th>
                <th scope="col">
                  Situação
                </th>
              </tr>
            </thead>
            <tbody>
              <tr
                v-for="r in rows"
                :key="r.chapter.key"
                :class="{ off: !r.chapter.included }"
              >
                <td>
                  <input
                    v-model="r.chapter.included"
                    type="checkbox"
                    :aria-label="`Importar ${r.chapter.source}`"
                    :disabled="locked(r) || !r.chapter.pages.length"
                  >
                </td>
                <td>
                  <input
                    v-model="r.chapter.number"
                    class="input number"
                    inputmode="decimal"
                    :aria-label="`Número de ${r.chapter.source}`"
                    :disabled="locked(r)"
                  >
                </td>
                <td>
                  <input
                    v-model="r.chapter.title"
                    class="input title"
                    maxlength="300"
                    :aria-label="`Título de ${r.chapter.source}`"
                    :disabled="locked(r)"
                  >
                  <span class="source">{{ r.chapter.source }}</span>
                </td>
                <td>
                  <select
                    v-model="r.chapter.volumeId"
                    class="input volume"
                    :aria-label="`Volume de ${r.chapter.source}`"
                    :disabled="locked(r)"
                  >
                    <option value="">
                      Nenhum
                    </option>
                    <option
                      v-for="v in volumes"
                      :key="v.id"
                      :value="v.id"
                    >
                      Vol. {{ v.number }}
                    </option>
                  </select>
                </td>
                <td class="pages">
                  {{ r.chapter.pages.length }}
                </td>
                <td class="status">
                  <template v-if="r.state === 'sending'">
                    <progress
                      :value="r.sent"
                      :max="r.chapter.pages.length"
                      :aria-label="`Envio do capítulo ${r.chapter.number}`"
                    />
                    <span>{{ Math.floor(r.sent) }} de {{ r.chapter.pages.length }}</span>
                  </template>
                  <span
                    v-else-if="r.state === 'done'"
                    class="issue ok"
                  >
                    <CircleCheck
                      :size="16"
                      aria-hidden="true"
                    />
                    <span>{{ r.outcome }} · <NuxtLink :to="`${group ? `/meu-grupo/${group.id}` : ''}/obras/${workId}/capitulos/${r.progress.chapterId}`">Abrir<span class="sr-only"> o capítulo {{ r.chapter.number }}</span></NuxtLink></span>
                  </span>
                  <span
                    v-if="r.error"
                    class="issue todo"
                  >
                    <CircleAlert
                      :size="16"
                      aria-hidden="true"
                    />
                    <span>{{ r.error }}</span>
                  </span>
                  <template v-if="r.chapter.included && (r.state === 'ready' || r.state === 'error')">
                    <span
                      v-for="i in issues.get(r.chapter.key)"
                      :key="i.text"
                      class="issue"
                      :class="i.blocking ? 'todo' : 'note'"
                    >
                      <component
                        :is="i.blocking ? CircleAlert : Info"
                        :size="16"
                        aria-hidden="true"
                      />
                      <span>{{ i.text }}</span>
                    </span>
                    <span
                      v-if="r.state === 'ready' && !issues.get(r.chapter.key)?.length"
                      class="issue ok"
                    >
                      <CircleCheck
                        :size="16"
                        aria-hidden="true"
                      />
                      <span>Pronto</span>
                    </span>
                  </template>
                  <span
                    v-else-if="r.state === 'ready'"
                    class="muted"
                  >{{ r.chapter.pages.length ? 'Não será importado' : 'Sem imagens' }}</span>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
        <div
          v-if="pending.length"
          class="actions"
        >
          <UiButton
            variant="primary"
            :loading="running"
            :disabled="!!blocked.length"
            @click="run"
          >
            {{ rows.some(r => r.state === 'error') ? 'Tentar novamente' : `Importar ${pending.length} capítulo(s)` }}
          </UiButton>
          <UiButton
            variant="ghost"
            :disabled="running"
            @click="clear"
          >
            Limpar lista
          </UiButton>
          <span class="muted">{{ blocked.length ? `Corrija ou desmarque ${blocked.length} capítulo(s) para continuar.` : `${pendingPages} página(s) · ${formatBytes(pendingBytes)}. Entram como rascunho.` }}</span>
        </div>
      </section>

      <section
        v-if="imported.length && !running && can('works.publish')"
        class="card"
        aria-labelledby="h-publicar"
      >
        <h2 id="h-publicar">
          Publicar os importados
        </h2>
        <form
          class="publish"
          novalidate
          @submit.prevent="publish"
        >
          <fieldset :disabled="publishing">
            <legend>Capítulos</legend>
            <label
              v-for="r in imported.filter(r => r.outcome === 'Rascunho')"
              :key="r.chapter.key"
              class="check"
            >
              <input
                v-model="chosen"
                type="checkbox"
                :value="r.chapter.key"
              >
              Capítulo {{ r.chapter.number }}
              <span
                v-if="mode === 'schedule' && plan.find(p => p.row === r)?.at"
                class="muted"
              >· {{ formatDateTime(plan.find(p => p.row === r)!.at!.toISOString()) }}</span>
            </label>
            <p
              v-if="!imported.some(r => r.outcome === 'Rascunho')"
              class="muted"
            >
              Todos já foram publicados ou agendados.
            </p>
          </fieldset>
          <fieldset :disabled="publishing">
            <legend>Quando</legend>
            <label class="check">
              <input
                v-model="mode"
                type="radio"
                value="schedule"
              >
              Agendar
            </label>
            <label class="check">
              <input
                v-model="mode"
                type="radio"
                value="now"
              >
              Publicar agora
            </label>
            <template v-if="mode === 'schedule'">
              <UiField
                label="Primeiro capítulo"
                :hint="`Fuso horário: ${timeZoneLabel(fromLocalInput(first) ?? undefined)}`"
                :error="scheduleError"
              >
                <UiInput
                  v-model="first"
                  type="datetime-local"
                />
              </UiField>
              <UiField
                label="Dias entre capítulos"
                hint="0 publica todos juntos; 7, um por semana."
              >
                <UiInput
                  v-model="everyDays"
                  type="number"
                  min="0"
                  max="365"
                />
              </UiField>
            </template>
          </fieldset>
          <div class="actions">
            <UiButton
              type="submit"
              variant="primary"
              :loading="publishing"
              :disabled="!plan.length"
            >
              {{ mode === 'now' ? 'Publicar' : 'Agendar' }}{{ plan.length ? ` ${plan.length} capítulo(s)` : '' }}
            </UiButton>
          </div>
        </form>
      </section>
    </StateBlock>
  </div>
</template>

<style scoped>
/* contains the visually hidden texts of the cells, or they widen the page */
.table-wrap {
  position: relative;
}

.import,
.import .card {
  display: grid;
  gap: var(--space-4);
  min-width: 0;
}

.import h1,
.import h2 {
  margin: 0;
}

.card + .card {
  margin-top: var(--space-4);
}

.drop {
  display: grid;
  justify-items: center;
  gap: var(--space-2);
  padding: var(--space-5);
  border: 2px dashed var(--border-strong);
  border-radius: var(--radius-lg);
  color: var(--muted);
  text-align: center;
}

.drop p {
  margin: 0;
}

.drop.dragging {
  border-color: var(--accent);
  background: var(--accent-soft);
  color: var(--accent-soft-fg);
}

.problems {
  margin: 0;
  padding-left: var(--space-5);
}

.section-head,
.actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-3);
}

.section-head {
  justify-content: space-between;
}

.language {
  width: 8rem;
  margin: 0;
}

.number {
  width: 5rem;
}

.title {
  min-width: 12rem;
}

.volume {
  width: 7rem;
}

.source {
  display: block;
  margin-top: var(--space-1);
  color: var(--muted);
  font-size: var(--text-xs);
  overflow-wrap: anywhere;
}

.pages {
  font-variant-numeric: tabular-nums;
}

.status {
  min-width: 14rem;
  font-size: var(--text-sm);
}

.status progress {
  width: 100%;
  accent-color: var(--accent);
}

.issue {
  display: flex;
  align-items: flex-start;
  gap: var(--space-2);
}

.issue svg {
  flex: none;
  margin-top: var(--space-0-5);
}

.issue.ok svg {
  color: var(--ok);
}

.issue.todo svg {
  color: var(--danger);
}

.issue.note svg {
  color: var(--warn);
}

.off .source,
.off .pages {
  text-decoration: line-through;
}

.publish {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 18rem), 1fr));
  gap: var(--space-4);
}

.publish .actions {
  grid-column: 1 / -1;
}

fieldset {
  display: grid;
  align-content: start;
  gap: var(--space-2);
  min-width: 0;
  margin: 0;
  padding: 0;
  border: 0;
}

legend {
  margin-bottom: var(--space-2);
  font-weight: var(--weight-semibold);
}

.check {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}
</style>
