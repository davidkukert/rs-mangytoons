<script setup lang="ts">
import { RotateCcw, Trash2 } from 'lucide-vue-next'
import { AD_ACCEPT, adImageProblem, type AdImage } from '~/utils/ads'

/** Image of an ad, shown as readers will see it. Nothing is sent here. */
const props = defineProps<{
  mobile?: boolean
  /** saved on the server */
  current: AdImage | null
  alt: string
  error?: string
}>()
const file = defineModel<File | null>('file', { required: true })
const removed = defineModel<boolean>('removed', { default: false })
const uid = useId()

const problem = ref<string | null>(null)
const preview = ref<string | null>(null)
watch(file, (f, _, onCleanup) => {
  preview.value = f ? URL.createObjectURL(f) : null
  const url = preview.value
  if (url) onCleanup(() => URL.revokeObjectURL(url))
}, { immediate: true })
const shown = computed(() => preview.value ?? (removed.value ? null : props.current?.url ?? null))
const message = computed(() => problem.value ?? props.error)

function sizeOf(f: File): Promise<{ w: number, h: number }> {
  const url = URL.createObjectURL(f)
  return new Promise<{ w: number, h: number }>((resolve) => {
    const img = new Image()
    img.onload = () => resolve({ w: img.naturalWidth, h: img.naturalHeight })
    img.onerror = () => resolve({ w: 0, h: 0 })
    img.src = url
  }).finally(() => URL.revokeObjectURL(url))
}
async function pick(e: Event) {
  const input = e.target as HTMLInputElement
  const f = input.files?.[0]
  input.value = ''
  if (!f) return
  const { w, h } = await sizeOf(f)
  problem.value = w ? adImageProblem(props.mobile, f, w, h) : 'Não foi possível ler esta imagem.'
  if (problem.value) return
  file.value = f
  removed.value = false
}
function undo() {
  file.value = null
  removed.value = false
  problem.value = null
}
</script>

<template>
  <div
    class="ad-image"
    :class="{ mobile }"
    role="group"
    :aria-labelledby="`${uid}-l`"
  >
    <span
      :id="`${uid}-l`"
      class="label"
    >{{ mobile ? 'Imagem para celular (opcional)' : 'Imagem para computador' }}</span>
    <figure v-if="shown">
      <figcaption>Publicidade</figcaption>
      <img
        :src="shown"
        :alt="alt || 'Imagem escolhida'"
      >
    </figure>
    <p
      v-else
      class="empty"
    >
      {{ mobile ? 'Sem ela, o celular mostra a do computador, menor.' : 'Nenhuma imagem.' }}
    </p>
    <div class="actions">
      <label class="btn btn-sm">
        {{ shown ? 'Trocar' : 'Escolher' }}<span class="sr-only"> a imagem para {{ mobile ? 'celular' : 'computador' }}</span>
        <input
          class="sr-only"
          type="file"
          :accept="AD_ACCEPT"
          :aria-describedby="message ? `${uid}-e ${uid}-h` : `${uid}-h`"
          :aria-invalid="!!message"
          @change="pick"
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
        v-else-if="mobile && current"
        size="sm"
        variant="danger"
        :icon="Trash2"
        @click="removed = true"
      >
        Remover
      </UiButton>
    </div>
    <p
      v-if="message"
      :id="`${uid}-e`"
      class="error"
      role="alert"
    >
      {{ message }}
    </p>
    <p
      :id="`${uid}-h`"
      class="hint"
    >
      {{ mobile ? 'Ex.: 640 × 200 ou 600 × 500 px.' : 'Ex.: 970 × 250 ou 1456 × 180 px.' }} Sem animação, até 500 KB.
    </p>
  </div>
</template>

<style scoped>
.ad-image {
  display: grid;
  gap: var(--space-2);
  align-content: start;
}

.label {
  font-weight: 600;
  font-size: var(--text-sm);
}

figure {
  max-width: 45.5rem;
  margin: 0;
}

.mobile figure {
  max-width: 20rem;
}

figcaption {
  color: var(--muted);
  font-size: var(--text-xs);
}

img {
  display: block;
  max-width: 100%;
  height: auto;
  border-radius: var(--radius-md);
}

.empty {
  margin: 0;
  padding: var(--space-4);
  border: 2px dashed var(--border-strong);
  border-radius: var(--radius-md);
  color: var(--muted);
  font-size: var(--text-sm);
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}

.error,
.hint {
  margin: 0;
  font-size: var(--text-sm);
}

.error {
  color: var(--danger);
}
</style>
