<script setup lang="ts">
import { READER_CHAPTER, UPDATE_PROGRESS } from '~/graphql/operations'
import type { ReaderChapter } from '~/graphql/types'
import { ApiError } from '#web-core/graphql'
import { ProgressSaver, type SaveStatus } from '~/utils/progress-saver'
import {
  clampPage, effectiveLayout, keyToAction, pageImageStyle, pagesToPreload, tapToAction, ZOOM_MAX, ZOOM_MIN, ZOOM_STEP,
  type NavAction, type ReaderDirection, type ReaderFit, type ReaderMode,
} from '~/utils/reader'

definePageMeta({ layout: false, key: r => r.fullPath })

const api = useApi()
const route = useRoute()
const router = useRouter()
const { signedIn } = useSession()
const { theme, themes, set: setTheme } = useTheme()
const settings = useReaderSettings()
const chapterId = String(route.params.id)

const detail = useAsync(() => api.request<{ chapter: ReaderChapter | null }>(READER_CHAPTER, { id: chapterId }))
const chapter = computed(() => detail.data.value?.chapter ?? null)
const total = computed(() => chapter.value?.pages.length ?? 0)
useHead(() => ({
  title: chapter.value?.work ? `${chapter.value.work.title} · ${chapterLabel(chapter.value)} — Mangytoons` : 'Leitor — Mangytoons',
}))

const layout = computed(() => effectiveLayout(settings.value, chapter.value?.work?.readingDirection ?? 'LTR'))
const mode = computed(() => layout.value.mode)
const dir = computed(() => layout.value.direction)

const current = ref(1)
const ui = ref(true)
const panel = ref(false)
const fullscreen = ref(false)
const ended = ref(false)

// ----- progress --------------------------------------------------------------
const saveStatus = ref<SaveStatus>('idle')
let saver: ProgressSaver | null = null

function setupSaver() {
  if (!signedIn.value || saver) return
  const deviceId = useDeviceId()
  saver = new ProgressSaver({
    store: localStorage,
    send: async (u, keepalive) => {
      await api.request(UPDATE_PROGRESS, { i: { ...u, deviceId } }, { keepalive })
    },
    isPermanent: e => e instanceof ApiError && !e.isTransient,
    onStatus: (s) => {
      saveStatus.value = s
    },
  })
  saver.restore()
}

const saveLabel = computed(() => ({
  idle: '',
  pending: 'Salvando…',
  saving: 'Salvando…',
  saved: 'Progresso salvo',
  retrying: 'Sem conexão — o progresso será salvo depois',
  error: 'Não foi possível salvar o progresso',
}[saveStatus.value]))

watch(current, (p) => {
  if (!chapter.value || !total.value) return
  saver?.push(chapter.value.id, p, p >= total.value)
  preload(p)
  if (mode.value === 'paged') ended.value = false
})

function onHide() {
  if (document.visibilityState === 'hidden') void saver?.flush(true)
}

// ----- preloading (nearby pages only) ------------------------------------------
const preloaded = new Set<number>()
function preload(p: number) {
  const pages = chapter.value?.pages
  if (!pages) return
  for (const n of pagesToPreload(p, pages.length, mode.value === 'vertical' ? 3 : 2, 1)) {
    if (preloaded.has(n)) continue
    preloaded.add(n)
    const img = new Image()
    img.decoding = 'async'
    img.src = pages[n - 1]!.image.url
  }
}

// ----- navigation --------------------------------------------------------------
const pageEls = ref<HTMLElement[]>([])
const scroller = ref<HTMLElement | null>(null)

function scrollToPage(p: number, smooth = true) {
  const el = pageEls.value[p - 1]
  el?.scrollIntoView({ behavior: smooth ? 'smooth' : 'auto', block: 'start', inline: 'start' })
}

function goTo(p: number) {
  const target = clampPage(p, total.value)
  if (mode.value === 'paged') current.value = target
  else scrollToPage(target)
}

function act(a: NavAction | 'menu') {
  if (!a) return
  if (a === 'menu') {
    ui.value = !ui.value
    return
  }
  if (a === 'first') return goTo(1)
  if (a === 'last') return goTo(total.value)
  if (a === 'next') {
    if (current.value >= total.value) {
      if (mode.value === 'paged') ended.value = true
      else scrollToEnd()
      return
    }
    return goTo(current.value + 1)
  }
  if (ended.value) {
    ended.value = false
    return
  }
  goTo(current.value - 1)
}

const endEl = ref<HTMLElement | null>(null)
function scrollToEnd() {
  endEl.value?.scrollIntoView({ behavior: 'smooth' })
}

function onKey(e: KeyboardEvent) {
  if (e.target instanceof HTMLElement && ['INPUT', 'SELECT', 'TEXTAREA'].includes(e.target.tagName)) return
  if (e.key === 'Escape' && panel.value) {
    panel.value = false
    return
  }
  if (e.key === 'f' || e.key === 'F') {
    toggleFullscreen()
    return
  }
  // vertical mode keeps native scrolling for up/down/space
  if (mode.value === 'vertical' && [' ', 'PageDown', 'PageUp', 'Home', 'End'].includes(e.key)) return
  const a = keyToAction(e.key, dir.value)
  if (a) {
    e.preventDefault()
    act(a)
  }
}

// tap zones and swipe (paged mode)
let down: { x: number, y: number, t: number } | null = null
function onPointerDown(e: PointerEvent) {
  down = { x: e.clientX, y: e.clientY, t: Date.now() }
}
function onPointerUp(e: PointerEvent) {
  if (!down) return
  const dx = e.clientX - down.x
  const dy = e.clientY - down.y
  const start = down
  down = null
  if (Math.abs(dx) > 50 && Math.abs(dx) > Math.abs(dy) && Date.now() - start.t < 800) {
    const towardsNext = dir.value === 'ltr' ? dx < 0 : dx > 0
    act(towardsNext ? 'next' : 'prev')
    return
  }
  if (Math.abs(dx) < 10 && Math.abs(dy) < 10) {
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect()
    act(tapToAction((e.clientX - rect.left) / rect.width, dir.value))
  }
}

// track the visible page in scrolling modes
let observer: IntersectionObserver | null = null
function observe() {
  observer?.disconnect()
  if (mode.value === 'paged' || !pageEls.value.length) return
  const horizontal = mode.value === 'horizontal'
  observer = new IntersectionObserver((entries) => {
    for (const en of entries) {
      if (en.isIntersecting) current.value = Number((en.target as HTMLElement).dataset.page)
    }
  }, {
    root: horizontal ? scroller.value : null,
    rootMargin: horizontal ? '0px -50% 0px -50%' : '-45% 0px -55% 0px',
  })
  pageEls.value.forEach(el => observer!.observe(el))
}

// ----- fullscreen / zoom ---------------------------------------------------------
function toggleFullscreen() {
  if (!document.fullscreenElement) void document.documentElement.requestFullscreen?.().catch(() => {})
  else void document.exitFullscreen?.()
}
function onFullscreen() {
  fullscreen.value = !!document.fullscreenElement
}
function zoom(delta: number) {
  settings.value.zoom = Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, settings.value.zoom + delta))
}

// ----- image failures: signed URLs may expire during long sessions ------------------
const failed = ref(new Set<number>())
function onImgError(n: number) {
  failed.value = new Set(failed.value).add(n)
}
async function retryImages() {
  failed.value = new Set()
  preloaded.clear()
  await detail.refresh()
}

// ----- lifecycle -------------------------------------------------------------------
watch(chapter, async (c) => {
  if (!c) return
  const q = Number(route.query.pagina)
  const start = Number.isFinite(q) && q > 0
    ? q
    : c.readState && !c.readState.completed ? c.readState.pageNumber : 1
  current.value = clampPage(start, c.pages.length)
  setupSaver()
  if (c.pages.length) saver?.push(c.id, current.value, current.value >= c.pages.length)
  preload(current.value)
  await nextTick()
  if (mode.value !== 'paged') scrollToPage(current.value, false)
  observe()
}, { once: true })

watch(mode, async () => {
  await nextTick()
  if (mode.value !== 'paged') scrollToPage(current.value, false)
  observe()
})

onMounted(() => {
  window.addEventListener('keydown', onKey)
  document.addEventListener('visibilitychange', onHide)
  window.addEventListener('pagehide', onHide)
  document.addEventListener('fullscreenchange', onFullscreen)
})
onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKey)
  document.removeEventListener('visibilitychange', onHide)
  window.removeEventListener('pagehide', onHide)
  document.removeEventListener('fullscreenchange', onFullscreen)
  observer?.disconnect()
  void saver?.flush(true)
  saver?.dispose()
})

const MODE_LABEL: Record<ReaderMode, string> = { vertical: 'Vertical (rolagem)', horizontal: 'Horizontal (rolagem)', paged: 'Página a página' }
const DIR_LABEL: Record<ReaderDirection, string> = { ltr: 'Esquerda → direita', rtl: 'Direita → esquerda' }
const FIT_LABEL: Record<ReaderFit, string> = { screen: 'Ajustar à tela', width: 'Ajustar à largura', height: 'Ajustar à altura', original: 'Tamanho original' }
const THEME_LABEL = { light: 'Claro', dark: 'Escuro', sepia: 'Sépia' } as const

const imgStyle = computed(() => pageImageStyle(mode.value, settings.value.fit, settings.value.zoom))

function nextChapter() {
  if (chapter.value?.next) router.push(`/ler/${chapter.value.next.id}`)
}
</script>

<template>
  <div
    class="reader"
    :class="[`mode-${mode}`, { 'ui-hidden': !ui, 'gap': settings.gap }]"
  >
    <StateBlock
      :pending="detail.pending.value && !chapter"
      :error="detail.error.value && !chapter ? detail.error.value : null"
      :empty="!detail.pending.value && !chapter"
      @retry="detail.refresh"
    >
      <template #empty>
        <h1>Capítulo indisponível</h1>
        <p>Ele pode ter sido removido ou ainda não foi publicado.</p>
        <NuxtLink
          class="btn"
          to="/catalogo"
        >Ir para o catálogo</NuxtLink>
      </template>

      <template v-if="chapter">
        <header
          v-show="ui"
          class="topbar"
        >
          <NuxtLink
            v-if="chapter.work"
            class="btn btn-sm"
            :to="`/obras/${chapter.work.slug}`"
            aria-label="Voltar para a obra"
          >←</NuxtLink>
          <div class="titles">
            <strong>{{ chapter.work?.title }}</strong>
            <span class="muted">{{ chapterLabel(chapter) }}</span>
          </div>
          <span
            class="save muted"
            role="status"
            aria-live="polite"
          >{{ saveLabel }}</span>
          <button
            class="btn btn-sm"
            :aria-pressed="fullscreen"
            aria-label="Tela cheia (F)"
            title="Tela cheia (F)"
            @click="toggleFullscreen"
          >
            ⛶
          </button>
          <button
            class="btn btn-sm"
            :aria-expanded="panel"
            aria-controls="ajustes"
            @click="panel = !panel"
          >
            Ajustes
          </button>
        </header>

        <aside
          v-if="panel"
          id="ajustes"
          class="panel card"
          aria-label="Ajustes de leitura"
        >
          <fieldset>
            <legend>Modo</legend>
            <label
              v-for="(label, key) in MODE_LABEL"
              :key="key"
            >
              <input
                v-model="settings.mode"
                type="radio"
                name="modo"
                :value="key"
              > {{ label }}
            </label>
          </fieldset>
          <fieldset>
            <legend>Direção</legend>
            <label
              v-for="(label, key) in DIR_LABEL"
              :key="key"
            >
              <input
                v-model="settings.direction"
                type="radio"
                name="direcao"
                :value="key"
              > {{ label }}
            </label>
          </fieldset>
          <fieldset>
            <legend>Ajuste</legend>
            <label
              v-for="(label, key) in FIT_LABEL"
              :key="key"
            >
              <input
                v-model="settings.fit"
                type="radio"
                name="ajuste"
                :value="key"
              > {{ label }}
            </label>
          </fieldset>
          <fieldset>
            <legend>Zoom: {{ settings.zoom }}%</legend>
            <div class="row">
              <button
                class="btn btn-sm"
                aria-label="Diminuir zoom"
                :disabled="settings.zoom <= ZOOM_MIN"
                @click="zoom(-ZOOM_STEP)"
              >
                −
              </button>
              <button
                class="btn btn-sm"
                @click="settings.zoom = 100"
              >
                100%
              </button>
              <button
                class="btn btn-sm"
                aria-label="Aumentar zoom"
                :disabled="settings.zoom >= ZOOM_MAX"
                @click="zoom(ZOOM_STEP)"
              >
                +
              </button>
            </div>
          </fieldset>
          <fieldset>
            <legend>Tema</legend>
            <label
              v-for="t in themes"
              :key="t"
            >
              <input
                type="radio"
                name="tema"
                :checked="theme === t"
                @change="setTheme(t)"
              > {{ THEME_LABEL[t] }}
            </label>
          </fieldset>
          <label><input
            v-model="settings.gap"
            type="checkbox"
          > Espaço entre páginas</label>
          <button
            class="btn btn-sm"
            @click="settings.mode = null; settings.direction = null"
          >
            Usar padrão da obra
          </button>
        </aside>

        <p
          v-if="failed.size"
          class="alert alert-error failed"
          role="alert"
        >
          Algumas páginas não carregaram.
          <button
            class="btn btn-sm"
            @click="retryImages"
          >
            Tentar novamente
          </button>
        </p>

        <div
          v-if="!total"
          class="empty muted"
        >
          Este capítulo ainda não tem páginas.
        </div>

        <!-- paged: one page at a time -->
        <div
          v-else-if="mode === 'paged'"
          class="stage"
          :dir="dir"
          @pointerdown="onPointerDown"
          @pointerup="onPointerUp"
        >
          <img
            v-if="!ended"
            :key="current"
            :src="chapter.pages[current - 1]!.image.url"
            :width="chapter.pages[current - 1]!.image.width"
            :height="chapter.pages[current - 1]!.image.height"
            :alt="`Página ${current} de ${total}`"
            :style="imgStyle"
            draggable="false"
            @error="onImgError(current)"
          >
          <div
            v-else
            class="end card"
          >
            <ReaderEnd
              :chapter="chapter"
              @next="nextChapter"
            />
          </div>
        </div>

        <!-- vertical / horizontal: continuous scrolling -->
        <div
          v-else
          ref="scroller"
          class="strip"
          :dir="mode === 'horizontal' ? dir : 'ltr'"
          @click.self="ui = !ui"
        >
          <figure
            v-for="p in chapter.pages"
            :key="p.number"
            ref="pageEls"
            class="page"
            :data-page="p.number"
            @click="ui = !ui"
          >
            <img
              :src="p.image.url"
              :width="p.image.width"
              :height="p.image.height"
              :alt="`Página ${p.number} de ${total}`"
              :loading="Math.abs(p.number - current) <= 2 ? 'eager' : 'lazy'"
              decoding="async"
              :style="imgStyle"
              @error="onImgError(p.number)"
            >
          </figure>
          <div
            ref="endEl"
            class="end card"
          >
            <ReaderEnd
              :chapter="chapter"
              @next="nextChapter"
            />
          </div>
        </div>

        <footer
          v-show="ui && total"
          class="bottombar"
        >
          <NuxtLink
            v-if="chapter.previous"
            class="btn btn-sm"
            :to="`/ler/${chapter.previous.id}`"
            :title="`Capítulo anterior: ${chapterLabel(chapter.previous)}`"
          ><span class="sr-only">Capítulo anterior: </span>« Cap. {{ chapter.previous.displayNumber }}</NuxtLink>
          <button
            class="btn btn-sm"
            aria-label="Página anterior"
            @click="act(dir === 'rtl' ? 'next' : 'prev')"
          >
            ‹
          </button>
          <label
            class="sr-only"
            for="pagina"
          >Página</label>
          <input
            id="pagina"
            class="slider"
            type="range"
            min="1"
            :max="total"
            :value="current"
            :dir="dir"
            :aria-valuetext="`Página ${current} de ${total}`"
            @change="goTo(Number(($event.target as HTMLInputElement).value))"
          >
          <span class="count">{{ current }} / {{ total }}</span>
          <button
            class="btn btn-sm"
            aria-label="Próxima página"
            @click="act(dir === 'rtl' ? 'prev' : 'next')"
          >
            ›
          </button>
          <NuxtLink
            v-if="chapter.next"
            class="btn btn-sm"
            :to="`/ler/${chapter.next.id}`"
            :title="`Próximo capítulo: ${chapterLabel(chapter.next)}`"
          ><span class="sr-only">Próximo capítulo: </span>Cap. {{ chapter.next.displayNumber }} »</NuxtLink>
        </footer>
      </template>
    </StateBlock>
  </div>
</template>

<style scoped>
.reader {
  min-height: 100dvh;
  background: var(--reader-bg);
}

.topbar,
.bottombar {
  position: fixed;
  left: 0;
  right: 0;
  z-index: var(--z-sticky);
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.5rem 0.75rem;
  background: color-mix(in srgb, var(--surface) 92%, transparent);
  border-bottom: 1px solid var(--border);
  backdrop-filter: blur(6px);
}

.topbar {
  top: 0;
}

.bottombar {
  bottom: 0;
  border-top: 1px solid var(--border);
  border-bottom: 0;
  padding-bottom: max(0.5rem, env(safe-area-inset-bottom));
}

.titles {
  display: grid;
  flex: 1;
  min-width: 0;
  line-height: 1.2;
}

.titles > * {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.save {
  font-size: 0.8rem;
}

@media (max-width: 560px) {
  .save {
    display: none;
  }
}

.slider {
  flex: 1;
  min-width: 4rem;
  accent-color: var(--accent);
}

.count {
  font-variant-numeric: tabular-nums;
  font-size: 0.9rem;
  white-space: nowrap;
}

.panel {
  position: fixed;
  top: 3.5rem;
  right: 0.5rem;
  z-index: calc(var(--z-sticky) + 1);
  width: min(320px, calc(100vw - 1rem));
  max-height: calc(100dvh - 8rem);
  overflow: auto;
  display: grid;
  gap: 0.75rem;
}

.panel fieldset {
  border: 0;
  padding: 0;
  margin: 0;
  display: grid;
  gap: 0.2rem;
}

.panel legend {
  font-weight: 700;
  margin-bottom: 0.2rem;
}

.failed {
  position: fixed;
  top: 4rem;
  left: 50%;
  transform: translateX(-50%);
  z-index: calc(var(--z-sticky) + 2);
}

.empty {
  display: grid;
  place-items: center;
  min-height: 100dvh;
}

/* vertical */
.mode-vertical .strip {
  display: grid;
  justify-items: center;
  padding-block: 3.5rem 4rem;
}

.page {
  margin: 0;
  display: flex;
  justify-content: center;
}

.page img,
.stage img {
  display: block;
  user-select: none;
  -webkit-user-drag: none;
}

.gap .page {
  margin-bottom: 0.75rem;
}

/* horizontal */
.mode-horizontal .strip {
  display: flex;
  height: 100dvh;
  overflow-x: auto;
  overflow-y: hidden;
  scroll-snap-type: x mandatory;
  align-items: center;
}

.mode-horizontal .page {
  scroll-snap-align: center;
  flex: 0 0 auto;
  height: 100dvh;
  align-items: center;
}

.gap.mode-horizontal .page {
  margin: 0 0.5rem;
}

/* paged */
.stage {
  display: flex;
  justify-content: center;
  align-items: flex-start;
  min-height: 100dvh;
  overflow: auto;
  touch-action: pan-y pinch-zoom;
  cursor: pointer;
}

.end {
  margin: 4rem auto;
  width: min(420px, 90vw);
  text-align: center;
  flex: 0 0 auto;
}

.mode-horizontal .end {
  margin: auto 2rem;
}
</style>
