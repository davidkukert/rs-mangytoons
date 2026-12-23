<script setup lang="ts">
import { CircleCheck, Clock, Download as DownloadIcon } from 'lucide-vue-next'

/** Keeps a chapter for offline reading, or deletes it from this browser. */
const props = defineProps<{ id: string, label: string }>()
const { has, coming, waiting, add, cancel, remove } = useDownloads()
const toast = useUiToast()
const kept = computed(() => has(props.id))
const share = computed(() => coming.value[props.id])
const queued = computed(() => waiting.value.some(w => w.id === props.id))

async function press() {
  if (queued.value) return cancel([props.id])
  if (!kept.value) return add([{ id: props.id, label: props.label }])
  await remove([props.id])
  toast.push({ title: 'Download apagado', tone: 'ok' })
}
</script>

<template>
  <button
    class="btn btn-ghost btn-sm btn-icon download"
    :class="{ kept }"
    type="button"
    :aria-label="kept ? `Apagar o download: ${label}` : queued ? `Cancelar o download: ${label}` : `Baixar: ${label}`"
    :title="kept ? 'Baixado. Clique para apagar' : queued ? 'Na fila. Clique para cancelar' : 'Baixar para ler sem internet'"
    @click="press"
  >
    <span
      v-if="share !== undefined"
      class="share"
    >{{ Math.round(share * 100) }}%</span>
    <component
      :is="kept ? CircleCheck : queued ? Clock : DownloadIcon"
      v-else
      :size="18"
      aria-hidden="true"
    />
  </button>
</template>

<style scoped>
.download {
  flex: none;
  min-width: 2.75rem;
  min-height: 2.75rem;
}

.kept {
  color: var(--ok);
}

.share {
  font-size: var(--text-xs);
}
</style>
