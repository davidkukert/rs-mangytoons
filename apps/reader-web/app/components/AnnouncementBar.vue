<script setup lang="ts">
import { Info, TriangleAlert, X } from 'lucide-vue-next'
import { ANNOUNCEMENTS } from '~/graphql/operations'
import { currentAnnouncement, parseDismissed, type Announcement } from '~/utils/announcements'

/** One notice of the team at a time; closing it is remembered on this device. */
const KEY = 'mangytoons.avisos-fechados'
const REFRESH_MS = 10 * 60_000

const api = useApi()
// drawn with the page: coming later, it would push everything down. Without the
// notices the site works the same: a failure is not shown
const list = ref<Announcement[]>([])
const { data, refresh } = useAsync(
  () => api.request<{ announcements: Announcement[] }>(ANNOUNCEMENTS).catch(() => null),
  { key: 'announcements' },
)
watch(data, d => d && (list.value = d.announcements), { immediate: true, flush: 'sync' })
const dismissed = ref<string[]>([])
const now = ref(Date.now())
const current = computed(() => currentAnnouncement(list.value, dismissed.value, now.value))

let loadedAt = now.value
function load() {
  loadedAt = Date.now()
  now.value = loadedAt
  void refresh()
}
function onVisible() {
  if (document.visibilityState === 'visible' && Date.now() - loadedAt > REFRESH_MS) load()
}

function dismiss(id: string) {
  // forget the ones that are over, so the list does not grow forever
  const known = list.value.map(a => a.id)
  dismissed.value = [...dismissed.value.filter(x => known.includes(x)), id]
  try {
    localStorage.setItem(KEY, JSON.stringify(dismissed.value))
  }
  catch {
    // storage blocked: closed only until the page is reloaded
  }
  // the button is gone: keep the keyboard near where it was
  document.getElementById('conteudo')?.focus({ preventScroll: true })
}

onMounted(() => {
  try {
    dismissed.value = parseDismissed(localStorage.getItem(KEY))
  }
  catch {
    // storage blocked
  }
  document.addEventListener('visibilitychange', onVisible)
})
onBeforeUnmount(() => document.removeEventListener('visibilitychange', onVisible))
</script>

<template>
  <section
    v-if="current"
    :key="current.id"
    :data-notice="current.id"
    class="notice"
    :class="{ warning: current.tone === 'WARNING' }"
    aria-label="Aviso da equipe"
  >
    <div class="container inner">
      <component
        :is="current.tone === 'WARNING' ? TriangleAlert : Info"
        class="icon"
        :size="18"
        aria-hidden="true"
      />
      <p class="text">
        {{ current.message }}
        <NuxtLink
          v-if="current.linkUrl"
          :to="current.linkUrl"
          class="link"
        >
          {{ current.linkLabel }}
        </NuxtLink>
      </p>
      <button
        class="btn btn-ghost btn-icon btn-sm"
        type="button"
        aria-label="Fechar aviso"
        @click="dismiss(current.id)"
      >
        <X
          :size="18"
          aria-hidden="true"
        />
      </button>
    </div>
  </section>
</template>

<style scoped>
.notice {
  border-bottom: var(--border-width) solid var(--border);
  background: var(--info-soft);
  color: var(--fg);
}

.notice.warning {
  background: var(--warning-soft);
}

.inner {
  display: flex;
  align-items: flex-start;
  gap: var(--space-3);
  padding-block: var(--space-2);
}

.icon {
  flex: none;
  margin-top: var(--space-1-5);
  color: var(--info);
}

.warning .icon {
  color: var(--warning);
}

.text {
  flex: 1;
  min-width: 0;
  margin: 0;
  padding-block: var(--space-1);
  font-size: var(--text-sm);
  overflow-wrap: anywhere;
}

.link {
  color: inherit;
  font-weight: var(--weight-semibold);
  text-decoration: underline;
}
</style>
