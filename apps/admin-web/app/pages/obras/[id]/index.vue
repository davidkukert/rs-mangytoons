<script setup lang="ts">
import { ArrowDown, ArrowUp, FileArchive } from 'lucide-vue-next'
import {
  AUDIT_LOGS, CREATE_CHAPTER, CREATE_VOLUME, DELETE_VOLUME, PURGE_WORK, REMOVE_COVER, REORDER_CHAPTERS,
  RESTORE_VOLUME, SET_COVER, UPDATE_VOLUME, UPDATE_WORK, WORK, WORK_ACTION, WORK_CONTENT,
} from '~/graphql/operations'
import type { AuditEntry, ChapterRow, Connection, Volume, WorkFull } from '~/graphql/types'
import type { WorkFormPayload } from '~/components/WorkForm.vue'

const api = useApi()
const route = useRoute()
const { can } = useSession()
const { parts, refresh: refreshParts } = useSiteParts()
onMounted(() => void refreshParts().catch(() => undefined))
const { confirm } = useConfirm()
const toast = useToast()
const { upload } = useUpload()
const id = String(route.params.id)

type Tab = 'dados' | 'conteudo' | 'desempenho' | 'historico'
const tab = computed<Tab>(() => (['dados', 'conteudo', 'desempenho', 'historico'].includes(String(route.query.aba)) ? route.query.aba as Tab : 'dados'))

const detail = useAsync(() => api.request<{ work: WorkFull | null }>(WORK, { id }))
const work = computed(() => detail.data.value?.work ?? null)
useHead(() => ({ title: `${work.value?.title ?? 'Obra'} — Mangytoons Admin` }))
useTrail(() => [{ label: work.value?.title ?? '' }])
const formKey = ref(0)

// ----- data -------------------------------------------------------------------
const saving = ref(false)
const saveError = ref<unknown>(null)
async function save(p: WorkFormPayload) {
  saving.value = true
  saveError.value = null
  try {
    const d = await api.request<{ updateWork: WorkFull }>(UPDATE_WORK, { id, i: p.input })
    let saved = d.updateWork
    try {
      if (p.cover) await upload(SET_COVER, { w: id, f: null }, [{ path: 'variables.f', file: p.cover, name: p.cover.name }])
      else if (p.removeCover) await api.request(REMOVE_COVER, { w: id })
      if (p.cover || p.removeCover) saved = (await api.request<{ work: WorkFull }>(WORK, { id })).work ?? saved
    }
    catch (e) {
      // the data was saved; only the cover is still pending in the form
      toast.error(new Error(`Dados salvos, mas a capa não foi atualizada: ${errorMessage(e)}`))
      return
    }
    detail.data.value = { work: saved }
    formKey.value++
    toast.ok('Alterações salvas.')
  }
  catch (e) {
    saveError.value = e
  }
  finally {
    saving.value = false
  }
}
const coverEditable = computed(() => can('media.upload') && can('works.manage'))

type WorkAction = 'publishWork' | 'unpublishWork' | 'archiveWork' | 'deleteWork' | 'restoreWork'
async function act(action: WorkAction, label: string, opts: { confirm?: string, danger?: boolean } = {}) {
  if (opts.confirm && !await confirm({ title: `${label}?`, message: opts.confirm, confirmLabel: label, danger: opts.danger })) return
  await withFeedback(async () => {
    const d = await api.request<Record<string, WorkFull>>(WORK_ACTION(action), { id })
    detail.data.value = { work: d[action]! }
    formKey.value++
  }, `${label}: concluído.`)
}

async function purge() {
  const w = work.value
  if (!w) return
  const ok = await confirm({
    title: 'Excluir definitivamente?',
    message: 'A obra, seus capítulos e páginas serão removidos de forma permanente. Esta ação não pode ser desfeita.',
    confirmLabel: 'Excluir definitivamente',
    danger: true,
    typeToConfirm: w.slug,
  })
  if (!ok) return
  if (await withFeedback(() => api.request(PURGE_WORK, { id }), 'Obra excluída definitivamente.')) await navigateTo('/obras')
}

// ----- content: volumes & chapters ------------------------------------------------
interface Content { work: { volumes: Volume[], chapters: Connection<ChapterRow> } | null }
const chapters = ref<ChapterRow[]>([])
const savedOrder = ref<string[]>([])
const volumes = ref<Volume[]>([])
const content = useAsync(async () => {
  const all: ChapterRow[] = []
  let after: string | null = null
  let vols: Volume[] = []
  do {
    const d: Content = await api.request<Content>(WORK_CONTENT, { id, after })
    if (!d.work) break
    vols = d.work.volumes
    all.push(...d.work.chapters.nodes)
    after = d.work.chapters.pageInfo.hasNextPage ? d.work.chapters.pageInfo.endCursor : null
  } while (after)
  chapters.value = all
  volumes.value = vols
  savedOrder.value = all.filter(c => !c.deletedAt).map(c => c.id)
  return true
}, { immediate: false, watch: [() => tab.value === 'conteudo'] })
onMounted(() => {
  if (tab.value === 'conteudo') void content.refresh()
})

const live = computed(() => chapters.value.filter(c => !c.deletedAt))
const deletedChapters = computed(() => chapters.value.filter(c => c.deletedAt))
const dirtyOrder = computed(() => orderChanged(live.value.map(c => c.id), savedOrder.value))
function move(index: number, delta: number) {
  const moved = moveItem(live.value, index, index + delta)
  chapters.value = [...moved, ...deletedChapters.value]
}
async function saveOrder() {
  await withFeedback(async () => {
    await api.request(REORDER_CHAPTERS, { w: id, ids: live.value.map(c => c.id) })
    savedOrder.value = live.value.map(c => c.id)
  }, 'Ordem de leitura salva.')
}

const newChapter = reactive({ number: '', title: '', language: 'pt-BR', volumeId: '' })
const chapterError = ref<unknown>(null)
async function createChapter() {
  chapterError.value = null
  try {
    const d = await api.request<{ createChapter: ChapterRow }>(CREATE_CHAPTER, {
      w: id,
      i: { number: Number(newChapter.number), title: newChapter.title.trim(), language: newChapter.language.trim(), volumeId: newChapter.volumeId || null },
    })
    toast.ok('Capítulo criado como rascunho.')
    await navigateTo(`/obras/${id}/capitulos/${d.createChapter.id}`)
  }
  catch (e) {
    chapterError.value = e
  }
}
const nextNumber = computed(() => String(Math.floor(Math.max(0, ...live.value.map(c => c.number))) + 1))
watch(nextNumber, (n) => {
  if (!newChapter.number) newChapter.number = n
}, { immediate: true })

const newVolume = reactive({ number: '', title: '' })
async function createVolume() {
  if (await withFeedback(() => api.request(CREATE_VOLUME, { w: id, i: { number: Number(newVolume.number), title: newVolume.title.trim() } }), 'Volume criado.')) {
    newVolume.number = ''
    newVolume.title = ''
    await content.refresh()
  }
}
const renaming = ref<Volume | null>(null)
const renameTitle = ref('')
const renameOpen = computed({
  get: () => renaming.value !== null,
  set: (v: boolean) => {
    if (!v) renaming.value = null
  },
})
function renameVolume(v: Volume) {
  renaming.value = v
  renameTitle.value = v.title
}
async function saveVolumeTitle() {
  const v = renaming.value
  if (!v) return
  if (await withFeedback(() => api.request(UPDATE_VOLUME, { id: v.id, i: { title: renameTitle.value.trim() } }), 'Volume atualizado.')) {
    renaming.value = null
    await content.refresh()
  }
}

const CHAPTER_COLUMNS: UiColumn[] = [
  { key: 'order', label: 'Ordem', width: '6rem' },
  { key: 'label', label: 'Capítulo' },
  { key: 'volume', label: 'Volume' },
  { key: 'language', label: 'Idioma' },
  { key: 'pageCount', label: 'Páginas', align: 'end' },
  { key: 'publicationStatus', label: 'Situação' },
  { key: 'updatedAt', label: 'Atualizado' },
]
const HISTORY_COLUMNS: UiColumn[] = [
  { key: 'createdAt', label: 'Quando' },
  { key: 'actor', label: 'Quem' },
  { key: 'action', label: 'Ação' },
  { key: 'changes', label: 'Alterações' },
]
async function toggleVolume(v: Volume) {
  if (!v.deletedAt && !await confirm({ title: `Excluir volume ${v.number}?`, message: 'Os capítulos continuam existindo. O volume pode ser restaurado.', confirmLabel: 'Excluir', danger: true })) return
  if (await withFeedback(() => api.request(v.deletedAt ? RESTORE_VOLUME : DELETE_VOLUME, { id: v.id }), v.deletedAt ? 'Volume restaurado.' : 'Volume excluído.')) await content.refresh()
}
const volumeLabel = (vid: string | null) => {
  const v = volumes.value.find(x => x.id === vid)
  return v ? `Vol. ${v.number}` : '—'
}

// ----- history ------------------------------------------------------------------
const history = useAsync(
  () => api.request<{ auditLogs: Connection<AuditEntry> }>(AUDIT_LOGS, { filter: { entityId: id } }),
  { immediate: false, watch: [() => tab.value === 'historico'] },
)
onMounted(() => {
  if (tab.value === 'historico' && can('audit.read')) void history.refresh()
})
</script>

<template>
  <div>
    <StateBlock
      :pending="detail.pending.value && !work"
      :error="detail.error.value"
      :empty="!detail.pending.value && !work"
      empty-text="Obra não encontrada."
      @retry="detail.refresh"
    >
      <template v-if="work">
        <div class="row spread head">
          <div>
            <h1>{{ work.title }}</h1>
            <div class="row">
              <PubBadge
                :status="work.publicationStatus"
                :deleted="!!work.deletedAt"
                :off-air="work.offAir"
              />
              <span class="muted">/{{ work.slug }} · atualizada {{ relativeTime(work.updatedAt) }}</span>
            </div>
          </div>
          <div class="row">
            <template v-if="!work.deletedAt">
              <button
                v-if="can('works.publish') && work.publicationStatus !== 'PUBLISHED'"
                class="btn btn-primary"
                @click="act('publishWork', 'Publicar', { confirm: 'A obra ficará visível para os leitores.' })"
              >
                Publicar
              </button>
              <button
                v-if="can('works.publish') && work.publicationStatus === 'PUBLISHED'"
                class="btn"
                @click="act('unpublishWork', 'Despublicar', { confirm: 'A obra deixará de aparecer para os leitores.' })"
              >
                Despublicar
              </button>
              <button
                v-if="can('works.manage') && work.publicationStatus !== 'ARCHIVED'"
                class="btn"
                @click="act('archiveWork', 'Arquivar', { confirm: 'Obras arquivadas saem do catálogo público.' })"
              >
                Arquivar
              </button>
              <button
                v-if="can('works.manage')"
                class="btn btn-danger"
                @click="act('deleteWork', 'Mover para a lixeira', { confirm: 'A obra sairá do catálogo e poderá ser restaurada depois.', danger: true })"
              >
                Lixeira
              </button>
            </template>
            <template v-else>
              <button
                v-if="can('works.manage')"
                class="btn btn-primary"
                @click="act('restoreWork', 'Restaurar')"
              >
                Restaurar
              </button>
              <button
                v-if="can('content.purge')"
                class="btn btn-danger solid"
                @click="purge"
              >
                Excluir definitivamente
              </button>
            </template>
          </div>
        </div>

        <div
          class="tabs"
          role="tablist"
        >
          <NuxtLink
            class="tab"
            role="tab"
            :aria-selected="tab === 'dados'"
            :to="{ query: { aba: 'dados' } }"
            replace
          >
            Dados
          </NuxtLink>
          <NuxtLink
            v-if="can('chapters.manage')"
            class="tab"
            role="tab"
            :aria-selected="tab === 'conteudo'"
            :to="{ query: { aba: 'conteudo' } }"
            replace
          >
            Volumes e capítulos
          </NuxtLink>
          <NuxtLink
            v-if="can('dashboard.read')"
            class="tab"
            role="tab"
            :aria-selected="tab === 'desempenho'"
            :to="{ query: { aba: 'desempenho' } }"
            replace
          >
            Desempenho
          </NuxtLink>
          <NuxtLink
            v-if="can('audit.read')"
            class="tab"
            role="tab"
            :aria-selected="tab === 'historico'"
            :to="{ query: { aba: 'historico' } }"
            replace
          >
            Histórico
          </NuxtLink>
        </div>

        <!-- data -->
        <div
          v-if="tab === 'dados'"
          class="data"
        >
          <TakedownNotice :work-id="id" />
          <p
            v-if="work.deletedAt"
            class="alert"
          >
            Obra na lixeira: restaure-a para editar.
          </p>
          <WorkForm
            v-else
            :key="formKey"
            :work="work"
            :busy="saving"
            :error="saveError"
            :cover-editable="coverEditable"
            submit-label="Salvar alterações"
            @submit="save"
          />
          <WorkDownloads
            v-if="can('works.manage')"
            :work-id="id"
          />
          <WorkComments
            v-if="can('comments.moderate')"
            :work-id="id"
          />
        </div>

        <!-- content -->
        <div v-else-if="tab === 'conteudo'">
          <StateBlock
            :pending="content.pending.value && !chapters.length"
            :error="content.error.value"
            @retry="content.refresh"
          >
            <section class="card block">
              <div class="row spread">
                <h2>Novo capítulo</h2>
                <UiButton
                  v-if="can('media.upload') && !work.deletedAt"
                  :icon="FileArchive"
                  :to="`/obras/${id}/importar`"
                >
                  Importar ZIP ou CBZ
                </UiButton>
              </div>
              <form
                class="toolbar"
                @submit.prevent="createChapter"
              >
                <div class="field">
                  <label for="ch-num">Número do capítulo</label>
                  <input
                    id="ch-num"
                    v-model="newChapter.number"
                    class="input small"
                    inputmode="decimal"
                    required
                  >
                </div>
                <div class="field grow">
                  <label for="ch-title">Título do capítulo</label>
                  <input
                    id="ch-title"
                    v-model="newChapter.title"
                    class="input"
                    maxlength="300"
                  >
                </div>
                <div class="field">
                  <label for="ch-lang">Idioma do capítulo</label>
                  <input
                    id="ch-lang"
                    v-model="newChapter.language"
                    class="input small"
                    maxlength="16"
                  >
                </div>
                <div class="field">
                  <label for="ch-vol">Volume</label>
                  <select
                    id="ch-vol"
                    v-model="newChapter.volumeId"
                    class="input"
                  >
                    <option value="">
                      Nenhum
                    </option>
                    <option
                      v-for="v in volumes.filter(v => !v.deletedAt)"
                      :key="v.id"
                      :value="v.id"
                    >
                      Vol. {{ v.number }} {{ v.title }}
                    </option>
                  </select>
                </div>
                <button
                  class="btn btn-primary"
                  :disabled="!newChapter.number"
                >
                  Criar
                </button>
              </form>
              <p
                v-if="chapterError"
                class="field-error"
                role="alert"
              >
                {{ errorMessage(chapterError) }}
              </p>
            </section>

            <PaidChapters
              v-if="can('billing.manage') && !work.deletedAt && parts?.sales"
              :work-id="id"
              :chapters="live"
              @changed="content.refresh"
            />

            <ChapterCredits
              v-if="can('groups.manage') && !work.deletedAt"
              :chapters="live"
              @changed="content.refresh"
            />

            <section class="block">
              <div class="row spread">
                <h2>Capítulos ({{ live.length }})</h2>
                <button
                  v-if="dirtyOrder"
                  class="btn btn-primary"
                  @click="saveOrder"
                >
                  Salvar ordem de leitura
                </button>
              </div>
              <UiDataTable
                :columns="CHAPTER_COLUMNS"
                :rows="live"
                :row-key="c => c.id"
                :density-toggle="false"
                label="Capítulos"
                empty-title="Nenhum capítulo ainda."
                empty-description="Crie o primeiro capítulo acima."
              >
                <template #cell-order="{ row }">
                  <span class="row-actions">
                    <button
                      type="button"
                      class="btn btn-ghost btn-sm btn-icon"
                      :disabled="live.indexOf(row) === 0"
                      :aria-label="`Mover capítulo ${row.displayNumber} para cima`"
                      @click="move(live.indexOf(row), -1)"
                    >
                      <ArrowUp
                        :size="14"
                        aria-hidden="true"
                      />
                    </button>
                    <button
                      type="button"
                      class="btn btn-ghost btn-sm btn-icon"
                      :disabled="live.indexOf(row) === live.length - 1"
                      :aria-label="`Mover capítulo ${row.displayNumber} para baixo`"
                      @click="move(live.indexOf(row), 1)"
                    >
                      <ArrowDown
                        :size="14"
                        aria-hidden="true"
                      />
                    </button>
                  </span>
                </template>
                <template #cell-label="{ row }">
                  <NuxtLink :to="`/obras/${id}/capitulos/${row.id}`">
                    {{ chapterLabel(row) }}
                  </NuxtLink>
                  <span
                    v-if="row.groups?.length"
                    class="muted"
                  > · {{ row.groups.map(g => g.name).join(', ') }}</span>
                </template>
                <template #cell-volume="{ row }">
                  {{ volumeLabel(row.volumeId) }}
                </template>
                <template #cell-publicationStatus="{ row }">
                  <PubBadge
                    :status="row.publicationStatus"
                    :scheduled-at="row.scheduledAt"
                    chapter
                    :review="row.review?.state"
                  />
                </template>
                <template #cell-updatedAt="{ row }">
                  {{ relativeTime(row.updatedAt) }}
                </template>
              </UiDataTable>
              <details
                v-if="deletedChapters.length"
                class="block"
              >
                <summary>Lixeira ({{ deletedChapters.length }})</summary>
                <ul>
                  <li
                    v-for="c in deletedChapters"
                    :key="c.id"
                  >
                    <NuxtLink :to="`/obras/${id}/capitulos/${c.id}`">
                      {{ chapterLabel(c) }}
                    </NuxtLink>
                  </li>
                </ul>
              </details>
            </section>

            <section class="card block">
              <h2>Volumes</h2>
              <ul class="volumes">
                <li
                  v-for="v in volumes"
                  :key="v.id"
                  :class="{ muted: v.deletedAt }"
                >
                  <span>Vol. {{ v.number }} {{ v.title }} <span
                    v-if="v.deletedAt"
                    class="badge danger"
                  >excluído</span></span>
                  <span class="row">
                    <UiButton
                      v-if="!v.deletedAt"
                      size="sm"
                      variant="ghost"
                      @click="renameVolume(v)"
                    >Renomear<span class="sr-only"> volume {{ v.number }}</span></UiButton>
                    <button
                      class="btn btn-sm"
                      :class="{ 'btn-danger': !v.deletedAt }"
                      @click="toggleVolume(v)"
                    >{{ v.deletedAt ? 'Restaurar' : 'Excluir' }}</button>
                  </span>
                </li>
              </ul>
              <form
                class="toolbar"
                @submit.prevent="createVolume"
              >
                <div class="field">
                  <label for="vol-num">Número do volume</label>
                  <input
                    id="vol-num"
                    v-model="newVolume.number"
                    class="input small"
                    inputmode="numeric"
                    required
                  >
                </div>
                <div class="field grow">
                  <label for="vol-title">Título do volume</label>
                  <input
                    id="vol-title"
                    v-model="newVolume.title"
                    class="input"
                    maxlength="300"
                  >
                </div>
                <button
                  class="btn"
                  :disabled="!newVolume.number"
                >
                  Adicionar volume
                </button>
              </form>
            </section>
          </StateBlock>
        </div>

        <WorkPerformance
          v-else-if="tab === 'desempenho'"
          :work-id="id"
        />

        <!-- history -->
        <div v-else>
          <StateBlock
            :pending="history.pending.value"
            :error="history.error.value"
            :empty="!history.data.value?.auditLogs.nodes.length"
            empty-text="Sem registros."
            @retry="history.refresh"
          >
            <UiDataTable
              :columns="HISTORY_COLUMNS"
              :rows="history.data.value?.auditLogs.nodes ?? []"
              :row-key="a => a.id"
              :density-toggle="false"
              label="Histórico da obra"
            >
              <template #cell-createdAt="{ row }">
                {{ formatDateTime(row.createdAt) }}
              </template>
              <template #cell-actor="{ row }">
                {{ row.actor?.username ?? 'sistema' }}
              </template>
              <template #cell-action="{ row }">
                <code>{{ row.action }}</code>
              </template>
              <template #cell-changes="{ row }">
                <AuditChanges :changes="row.changes" />
              </template>
            </UiDataTable>
          </StateBlock>
        </div>

        <UiDialog
          v-model:open="renameOpen"
          :title="renaming ? `Renomear o volume ${renaming.number}` : ''"
          size="sm"
        >
          <form
            class="rename"
            @submit.prevent="saveVolumeTitle"
          >
            <div class="field">
              <label for="vol-rename">Título do volume</label>
              <input
                id="vol-rename"
                v-model="renameTitle"
                class="input"
                maxlength="300"
              >
            </div>
            <div class="row-actions end">
              <UiButton
                variant="ghost"
                @click="renaming = null"
              >
                Cancelar
              </UiButton>
              <UiButton
                type="submit"
                variant="primary"
              >
                Salvar
              </UiButton>
            </div>
          </form>
        </UiDialog>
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

.grow {
  flex: 1 1 14rem;
}

.small {
  width: 7rem;
}

.end {
  display: flex;
  justify-content: flex-end;
}

.volumes {
  list-style: none;
  padding: 0;
  margin: 0 0 1rem;
}

.volumes li {
  display: flex;
  justify-content: space-between;
  gap: 1rem;
  padding: 0.4rem 0;
  border-bottom: 1px solid var(--border);
}
</style>
