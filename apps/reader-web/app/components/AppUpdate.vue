<script setup lang="ts">
import { Smartphone, X } from 'lucide-vue-next'
import { APP_MIN_VERSION } from '~/graphql/operations'

/**
 * Only inside the Android app: tells when the site offers a newer one, and
 * stops when this one is too old to go on. Offline nothing is asked, so what
 * was downloaded can always be read.
 */
const KEY = 'mt.app-update'
const EVERY_MS = 6 * 3_600_000
const { appVersion, siteUrl } = useRuntimeConfig().public
const api = useApi()
const newer = ref('')
const tooOld = ref(false)
const dismissed = ref(localStorage.getItem(KEY))
const page = `${siteUrl}/aplicativo`
const route = useRoute()
// never over the pages of a chapter
const shown = computed(() => !!newer.value && newer.value !== dismissed.value && !route.path.startsWith('/ler/'))

let last = 0
async function check() {
  if (!appVersion || !navigator.onLine || Date.now() - last < EVERY_MS) return
  last = Date.now()
  // apart: a site that doesn't answer must not hold what the API says
  await Promise.all([
    api.request<{ appMinVersion: string | null }>(APP_MIN_VERSION).then(({ appMinVersion: min }) => {
      tooOld.value = !!min && isOlder(appVersion, min)
    }, () => {
      last = 0
    }),
    fetch(`${siteUrl}/app/release.json`, { cache: 'no-store', signal: AbortSignal.timeout(20_000) })
      .then(r => r.json()).then(parseRelease).catch(() => null)
      .then((release) => {
        newer.value = release && isOlder(appVersion, release.version) ? release.version : ''
      }),
  ])
}
function dismiss() {
  dismissed.value = newer.value
  localStorage.setItem(KEY, newer.value)
}

const box = ref<HTMLDialogElement | null>(null)
watch(tooOld, async (yes) => {
  await nextTick()
  if (yes) box.value?.showModal()
})
// the way out may come after the message
watch(newer, async () => {
  await nextTick()
  if (tooOld.value) box.value?.querySelector('a')?.focus()
})
const onVisible = () => {
  if (document.visibilityState === 'visible') void check()
}
onMounted(() => {
  void check()
  document.addEventListener('visibilitychange', onVisible)
  window.addEventListener('online', onVisible)
})
onBeforeUnmount(() => {
  document.removeEventListener('visibilitychange', onVisible)
  window.removeEventListener('online', onVisible)
})
</script>

<template>
  <dialog
    v-if="tooOld"
    ref="box"
    class="update-needed"
    aria-labelledby="atualizar"
    @cancel.prevent
    @close="box?.showModal()"
  >
    <Smartphone
      :size="32"
      aria-hidden="true"
    />
    <h2 id="atualizar">
      Atualize o aplicativo
    </h2>
    <p>Esta versão ({{ appVersion }}) não funciona mais. Sua conta, seu progresso e seus downloads continuam guardados.</p>
    <a
      v-if="newer"
      class="btn btn-primary"
      :href="page"
      target="_blank"
      rel="noopener"
    >Baixar a versão {{ newer }}</a>
    <p v-else>
      Instale a versão nova pelo mesmo lugar de onde veio esta.
    </p>
  </dialog>
  <section
    v-else-if="shown"
    class="update"
    aria-label="Versão nova do aplicativo"
  >
    <p>
      Há uma versão nova do aplicativo.
      <a
        :href="page"
        target="_blank"
        rel="noopener"
      >Baixar a {{ newer }}</a>
    </p>
    <button
      class="btn btn-ghost btn-icon btn-sm"
      type="button"
      aria-label="Agora não"
      @click="dismiss"
    >
      <X
        :size="18"
        aria-hidden="true"
      />
    </button>
  </section>
</template>

<style scoped>
.update {
  position: fixed;
  inset: auto var(--space-3) calc(var(--bottom-nav-h) + env(safe-area-inset-bottom) + var(--space-3));
  z-index: var(--z-toast);
  display: flex;
  gap: var(--space-2);
  align-items: center;
  justify-content: space-between;
  max-width: 28rem;
  margin-inline: auto;
  padding: var(--space-3) var(--space-4);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface);
  color: var(--fg);
  box-shadow: var(--shadow-lg);
  font-size: var(--text-sm);
}

p {
  margin: 0;
}

.update a {
  color: var(--accent-text);
  font-weight: var(--weight-semibold);
}

.update-needed {
  width: 100vw;
  height: 100dvh;
  max-width: none;
  max-height: none;
  border: 0;
  padding: var(--space-6);
  background: var(--bg);
  color: var(--fg);
}

.update-needed[open] {
  display: grid;
  gap: var(--space-4);
  place-content: center;
  justify-items: center;
  text-align: center;
}

.update-needed h2 {
  margin: 0;
}

.update-needed p {
  max-width: 24rem;
}
</style>
