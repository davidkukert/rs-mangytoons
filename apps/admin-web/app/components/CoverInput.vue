<script setup lang="ts">
import { ImagePlus, RotateCcw, Trash2 } from 'lucide-vue-next'
import { ACCEPT_ATTR, ACCEPTED_NAMES, canPreview, checkFiles } from '~/utils/upload'
import { coverCrop } from '~/utils/work-form'

/**
 * Cover of a work: drop or pick an image, see it as the reader will (2:3),
 * remove it. Nothing is sent here: the chosen file (or the removal) is part
 * of the form and goes with "Salvar".
 */
const props = defineProps<{
  /** cover saved on the server */
  current: { url: string } | null
  title: string
  disabled?: boolean
}>()
const file = defineModel<File | null>('file', { default: null })
const removed = defineModel<boolean>('removed', { default: false })
const toast = useToast()

const dragging = ref(false)
const preview = ref<string | null>(null)
const size = ref<{ w: number, h: number } | null>(null)
watch(file, (f, _, onCleanup) => {
  size.value = null
  if (!f || !canPreview(f)) {
    preview.value = null
    return
  }
  const url = URL.createObjectURL(f)
  preview.value = url
  onCleanup(() => URL.revokeObjectURL(url))
}, { immediate: true })

const shown = computed(() => preview.value ?? (removed.value || file.value ? null : props.current?.url ?? null))
const crop = computed(() => (size.value ? coverCrop(size.value.w, size.value.h) : 'ok'))

function take(list: FileList | null | undefined) {
  const f = list?.[0]
  if (!f) return
  const problem = checkFiles([f])[0]
  if (problem) {
    toast.error(new Error(`${problem.name}: ${problem.reason}`))
    return
  }
  file.value = f
  removed.value = false
}
function onPick(e: Event) {
  const input = e.target as HTMLInputElement
  take(input.files)
  input.value = ''
}
function onDrop(e: DragEvent) {
  dragging.value = false
  if (!props.disabled) take(e.dataTransfer?.files)
}
function onLoad(e: Event) {
  const img = e.target as HTMLImageElement
  size.value = { w: img.naturalWidth, h: img.naturalHeight }
}
function remove() {
  file.value = null
  removed.value = !!props.current
}
function undo() {
  file.value = null
  removed.value = false
}
</script>

<template>
  <div class="cover-input">
    <div
      class="frame"
      :class="{ dragging, empty: !shown }"
      @dragover.prevent="dragging = !disabled"
      @dragleave="dragging = false"
      @drop.prevent="onDrop"
    >
      <img
        v-if="shown"
        :src="shown"
        :alt="`Capa de ${title || 'obra sem título'}`"
        @load="onLoad"
      >
      <div
        v-else
        class="placeholder"
      >
        <ImagePlus
          :size="28"
          aria-hidden="true"
        />
        <span>{{ file ? 'Sem prévia para TIFF' : removed ? 'A capa será removida ao salvar' : 'Arraste uma imagem para cá' }}</span>
      </div>
    </div>
    <p
      v-if="file"
      class="note"
      role="status"
    >
      Nova capa: será enviada ao salvar.
      <template v-if="crop !== 'ok'">
        A imagem é {{ crop === 'wide' ? 'mais larga' : 'mais alta' }} que 2:3 e será recortada nas listas.
      </template>
    </p>
    <div
      v-if="!disabled"
      class="actions"
    >
      <label class="btn btn-sm">
        {{ shown ? 'Trocar capa' : 'Escolher imagem' }}
        <input
          class="sr-only"
          type="file"
          :accept="ACCEPT_ATTR"
          @change="onPick"
        >
      </label>
      <UiButton
        v-if="file || removed"
        size="sm"
        variant="ghost"
        :icon="RotateCcw"
        @click="undo"
      >
        Desfazer
      </UiButton>
      <UiButton
        v-else-if="current"
        size="sm"
        variant="danger"
        :icon="Trash2"
        @click="remove"
      >
        Remover
      </UiButton>
    </div>
    <p class="hint">
      Proporção 2:3 (ex.: 800 × 1200 px). {{ ACCEPTED_NAMES }} até 20 MB; o site converte para WebP.
    </p>
  </div>
</template>

<style scoped>
.cover-input {
  display: grid;
  gap: var(--space-2);
  max-width: 14rem;
}

/* the reader shows covers at 2:3, cropped from the center */
.frame {
  aspect-ratio: 2 / 3;
  overflow: hidden;
  border: 2px dashed transparent;
  border-radius: var(--radius-md);
  background: var(--surface-2);
}

.frame.empty {
  border-color: var(--border-strong);
}

.frame.dragging {
  border-color: var(--accent);
  background: var(--accent-soft);
}

.frame img {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.placeholder {
  display: grid;
  place-content: center;
  justify-items: center;
  gap: var(--space-2);
  height: 100%;
  padding: var(--space-3);
  color: var(--muted);
  font-size: var(--text-sm);
  text-align: center;
}

.note {
  margin: 0;
  color: var(--accent-soft-fg);
  font-size: var(--text-sm);
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}
</style>
