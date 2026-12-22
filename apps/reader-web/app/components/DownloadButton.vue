<script setup lang="ts">
import { CircleCheck, Download as DownloadIcon } from 'lucide-vue-next'

/** Keeps a chapter for offline reading, or deletes it from this browser. */
const props = defineProps<{ id: string, label: string }>()
const { has, coming, add, remove } = useDownloads()
const toast = useUiToast()
const kept = computed(() => has(props.id))
const share = computed(() => coming.value[props.id])

async function press() {
  if (kept.value) {
    await remove([props.id])
    toast.push({ title: 'Download apagado', tone: 'ok' })
    return
  }
  try {
    await add(props.id)
  }
  catch (e) {
    toast.push({ title: `${props.label} não foi baixado`, description: errorMessage(e), tone: 'danger' })
  }
}
</script>

<template>
  <button
    class="btn btn-ghost btn-sm btn-icon download"
    :class="{ kept }"
    type="button"
    :disabled="share !== undefined"
    :aria-label="kept ? `Apagar o download: ${label}` : share !== undefined ? `Baixando: ${label}` : `Baixar: ${label}`"
    :title="kept ? 'Baixado. Clique para apagar' : 'Baixar para ler sem internet'"
    @click="press"
  >
    <span
      v-if="share !== undefined"
      class="share"
    >{{ Math.round(share * 100) }}%</span>
    <component
      :is="kept ? CircleCheck : DownloadIcon"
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
