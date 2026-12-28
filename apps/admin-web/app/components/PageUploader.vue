<script setup lang="ts">
import { CircleAlert, CircleCheck, Upload } from 'lucide-vue-next'
import { UPLOAD_PAGES } from '~/graphql/operations'
import type { PageRow } from '~/graphql/types'
import { ACCEPT_ATTR, ACCEPTED_NAMES, batchFiles, checkFiles, isTooSlow, naturalCompare, pace, perFileProgress, type FileProblem } from '~/utils/upload'

/**
 * Page upload: drop or pick images, they are sorted by name and sent in
 * batches, with the progress of each file. Files that were sent leave the
 * queue, so a failure can be retried with the rest.
 */
const props = defineProps<{ chapterId: string }>()
const emit = defineEmits<{ uploaded: [pages: PageRow[]] }>()
/** true while files wait in the queue or are being sent */
const pending = defineModel<boolean>('pending', { default: false })
const { upload } = useUpload()
const toast = useToast()

interface Item { key: string, file: File, sent: number, state: 'waiting' | 'sending' | 'done' | 'error' }
const items = ref<Item[]>([])
const problems = ref<FileProblem[]>([])
const sending = ref(false)
const dragging = ref(false)
let seq = 0

const waiting = computed(() => items.value.filter(i => i.state !== 'done'))
const waitingBytes = computed(() => waiting.value.reduce((n, i) => n + i.file.size, 0))
const done = computed(() => items.value.filter(i => i.state === 'done').length)
watchEffect(() => {
  pending.value = sending.value || waiting.value.length > 0
})

function addFiles(list: FileList | File[] | null | undefined) {
  if (!list) return
  const files = [...list]
  const bad = checkFiles(files)
  problems.value = bad
  const badNames = new Set(bad.map(b => b.name))
  const kept = items.value.filter(i => i.state !== 'done')
  const added = files.filter(f => !badNames.has(f.name)).map(file => ({ key: `f${++seq}`, file, sent: 0, state: 'waiting' as const }))
  items.value = [...kept, ...added].sort((a, b) => naturalCompare(a.file.name, b.file.name))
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
function clear() {
  items.value = []
  problems.value = []
}

async function send() {
  const queue = waiting.value
  if (!queue.length || sending.value) return
  sending.value = true
  let sentFiles = 0
  try {
    while (sentFiles < queue.length) {
      const batch = batchFiles(queue.slice(sentFiles).map(i => i.file))[0]!
      const batchItems = queue.slice(sentFiles, sentFiles + batch.length)
      batchItems.forEach((i) => {
        i.state = 'sending'
        i.sent = 0
      })
      try {
        const d = await upload<{ uploadPages: PageRow[] }>(
          UPLOAD_PAGES,
          { c: props.chapterId, files: batch.map(() => null) },
          batch.map((f, j) => ({ path: `variables.files.${j}`, file: f, name: f.name })),
          (loaded) => {
            perFileProgress(batch.map(f => f.size), loaded).forEach((n, j) => {
              batchItems[j]!.sent = n
            })
          },
        )
        batchItems.forEach((i) => {
          i.state = 'done'
          i.sent = i.file.size
        })
        emit('uploaded', d.uploadPages)
      }
      catch (e) {
        const again = isTooSlow(e) && pace.slowDown(batch.length)
        batchItems.forEach((i) => {
          i.state = again ? 'waiting' : 'error'
          i.sent = 0
        })
        if (again) continue
        throw e
      }
      sentFiles += batch.length
    }
    toast.ok(`${sentFiles} página(s) enviada(s).`)
    items.value = []
  }
  catch (e) {
    toast.error(e)
  }
  finally {
    sending.value = false
  }
}

const pct = (i: Item) => Math.round((i.sent / (i.file.size || 1)) * 100)
</script>

<template>
  <div class="page-uploader">
    <div
      class="drop"
      :class="{ dragging }"
      @dragover.prevent="dragging = true"
      @dragleave="dragging = false"
      @drop.prevent="onDrop"
    >
      <Upload
        :size="24"
        aria-hidden="true"
      />
      <p>Arraste as imagens das páginas para cá ou</p>
      <label class="btn btn-sm">
        Escolher arquivos
        <input
          class="sr-only"
          type="file"
          multiple
          :accept="ACCEPT_ATTR"
          :disabled="sending"
          @change="onPick"
        >
      </label>
      <p class="hint">
        {{ ACCEPTED_NAMES }}, até 20 MB cada; o site converte para WebP. Os arquivos são ordenados pelo nome (001, 002, …) e entram no fim do capítulo.
      </p>
    </div>

    <div
      v-if="problems.length"
      role="alert"
    >
      <ul class="problems">
        <li
          v-for="p in problems"
          :key="p.name"
          class="field-error"
        >
          {{ p.name }}: {{ p.reason }}
        </li>
      </ul>
    </div>

    <template v-if="items.length">
      <p class="summary">
        <strong>{{ waiting.length }}</strong> arquivo(s) na fila · {{ formatBytes(waitingBytes) }}
        <span v-if="sending"> · {{ done }} de {{ items.length }} enviados</span>
      </p>
      <ol
        class="files"
        aria-label="Arquivos a enviar"
      >
        <li
          v-for="i in items"
          :key="i.key"
          :class="i.state"
        >
          <span class="name">{{ i.file.name }}</span>
          <span class="size">{{ formatBytes(i.file.size) }}</span>
          <progress
            :value="i.sent"
            :max="i.file.size || 1"
            :aria-label="`Envio de ${i.file.name}`"
          />
          <span class="state">
            <template v-if="i.state === 'done'">
              <CircleCheck
                :size="16"
                aria-hidden="true"
              /> enviado
            </template>
            <template v-else-if="i.state === 'error'">
              <CircleAlert
                :size="16"
                aria-hidden="true"
              /> falhou
            </template>
            <template v-else-if="i.state === 'sending'">{{ pct(i) < 100 ? `${pct(i)}%` : 'convertendo' }}</template>
            <template v-else>na fila</template>
          </span>
        </li>
      </ol>
      <div class="actions">
        <UiButton
          variant="primary"
          :loading="sending"
          :disabled="!waiting.length"
          @click="send"
        >
          Enviar {{ waiting.length }} página(s)
        </UiButton>
        <UiButton
          variant="ghost"
          :disabled="sending"
          @click="clear"
        >
          Limpar fila
        </UiButton>
      </div>
    </template>
  </div>
</template>

<style scoped>
.page-uploader {
  display: grid;
  gap: var(--space-3);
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

.summary {
  margin: 0;
}

.files {
  display: grid;
  gap: var(--space-1);
  max-height: 16rem;
  margin: 0;
  padding: 0;
  overflow: auto;
  list-style: none;
  font-size: var(--text-sm);
}

.files li {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 5rem 8rem 6rem;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-1) var(--space-2);
  border-radius: var(--radius-sm);
}

.files li:nth-child(odd) {
  background: var(--surface-2);
}

.name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.size,
.state {
  color: var(--muted);
  font-variant-numeric: tabular-nums;
}

.state {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
}

.done .state {
  color: var(--ok);
}

.error .state {
  color: var(--danger);
}

progress {
  width: 100%;
  accent-color: var(--accent);
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}

@media (width < 640px) {
  .files li {
    grid-template-columns: minmax(0, 1fr) auto;
  }

  .size,
  progress {
    display: none;
  }
}
</style>
