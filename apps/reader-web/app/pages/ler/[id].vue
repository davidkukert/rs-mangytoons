<script setup lang="ts">
import { ArrowLeft, ChevronLeft, ChevronRight, Flag, Keyboard, Maximize, MessageCircle, Minimize, Settings2 } from 'lucide-vue-next'
import { COMMENT_SPACE, COUNT_READING, READER_CHAPTER } from '~/graphql/operations'
import type { CommentSpace, ReaderChapter } from '~/graphql/types'
import type { PlaceAds } from '~/utils/ads'
import { ApiError } from '#web-core/graphql'
import { AutoHide } from '~/utils/auto-hide'
import { firstToday } from '~/utils/counted'
import {
  clampPage, effectiveLayout, keyToAction, pageImageStyle, pageSource, pagesToPreload, SHORTCUTS, spreadIndex, spreads, tapToAction,
  ZOOM_MAX, ZOOM_MIN, ZOOM_STEP, type NavAction,
} from '~/utils/reader'

definePageMeta({ layout: false, key: r => r.fullPath })

const api = useApi()
const route = useRoute()
const router = useRouter()
const { signedIn } = useSession()
const { override: overrideTheme } = useTheme()
const settings = useReaderSettings()
const chapterId = String(route.params.id)

const { saver, status: saveStatus } = useProgressSaver()
saveStatus.value = 'idle'
const downloads = useDownloads()
let local: ReaderChapter | null = null
function release() {
  local?.pages.forEach(p => URL.revokeObjectURL(p.image.url))
  local = null
}
/** Offline, what was downloaded; online, only its images (saves data). */
const detail = useAsync(async () => {
  release()
  const kept = await downloads.open(chapterId)
  local = kept
  try {
    const { chapter: c } = await api.request<{ chapter: ReaderChapter | null }>(READER_CHAPTER, { id: chapterId })
    if (!c || c.locked || kept?.pages.length !== c.pages.length) return { chapter: c }
    return { chapter: { ...c, pages: kept.pages } }
  }
  catch (e) {
    if (!kept || !(e instanceof ApiError && e.isTransient)) throw e
    const unsent = saver.unsent(chapterId)
    return { chapter: { ...kept, readState: unsent ?? kept.readState } }
  }
})
const chapter = computed(() => detail.data.value?.chapter ?? null)
// at the end of the chapter only, and never when reading offline
const { adFor } = useAds()
const promo = shallowRef<PlaceAds | null>(null)
watch(() => chapter.value?.work?.slug, async (slug) => {
  if (slug && navigator.onLine) promo.value = await adFor('CHAPTER_END', slug)
})
const total = computed(() => chapter.value?.pages.length ?? 0)
useHead(() => ({
  title: chapter.value?.work ? `${chapter.value.work.title} · ${chapterLabel(chapter.value)} — Mangytoons` : 'Leitor — Mangytoons',
}))

// ----- layout -----------------------------------------------------------------------
const canDouble = ref(false)
const layout = computed(() => effectiveLayout(settings.value, chapter.value?.work?.readingDirection ?? 'LTR'))
// double pages fall back to single pages on narrow or portrait screens
const mode = computed(() => (layout.value.mode === 'double' && !canDouble.value ? 'paged' : layout.value.mode))
const dir = computed(() => layout.value.direction)
const paginated = computed(() => mode.value === 'paged' || mode.value === 'double')
const imgStyle = computed(() => pageImageStyle(mode.value, settings.value.fit, settings.value.zoom, settings.value.maxWidth))

/** the screen, to choose how large an image it needs; ignores the height alone, which phones change while scrolling */
const screen = shallowRef({ w: innerWidth, h: innerHeight, dpr: devicePixelRatio })
function onResize() {
  if (innerWidth !== screen.value.w || devicePixelRatio !== screen.value.dpr) screen.value = { w: innerWidth, h: innerHeight, dpr: devicePixelRatio }
}
const sources = computed(() => {
  const { w, h, dpr } = screen.value
  const room = { w: mode.value === 'double' ? w / 2 : w, h, dpr }
  return chapter.value?.pages.map(p => pageSource(p.image, settings.value, mode.value, room)) ?? []
})

const current = ref(1)
const ended = ref(false)
const spreadList = computed(() => spreads(total.value))
/** pages on screen in paginated modes */
const shown = computed(() => {
  if (mode.value === 'double') return spreadList.value[spreadIndex(current.value, total.value)] ?? []
  return total.value ? [current.value] : []
})
/** last page on screen: what counts as read */
const lastShown = computed(() => shown.value.at(-1) ?? current.value)

// ----- interface: auto-hide, panels, help, first-use hint -------------------------------
const chrome = ref(true)
const hider = new AutoHide((v) => {
  chrome.value = v
})
const panel = ref(false)
const help = ref(false)
const report = ref(false)
const comments = ref(false)
const fullscreen = ref(false)
const HINT_KEY = 'mt.reader.hint'
const hint = ref(false)
watch(panel, v => hider.pin('panel', v))
watch(help, v => hider.pin('help', v))
watch(report, v => hider.pin('report', v))
watch(comments, v => hider.pin('comments', v))

function onBarsFocusOut(e: FocusEvent) {
  const next = e.relatedTarget as Node | null
  if (!next || !(e.currentTarget as HTMLElement).contains(next)) hider.pin('focus', false)
}
function dismissHint() {
  if (!hint.value) return
  hint.value = false
  localStorage.setItem(HINT_KEY, '1')
}

// ----- progress -----------------------------------------------------------------------
const saveLabel = computed(() => ({
  idle: '',
  pending: 'Salvando…',
  saving: 'Salvando…',
  saved: 'Progresso salvo',
  retrying: 'Sem conexão — o progresso será salvo depois',
  error: 'Não foi possível salvar o progresso',
}[saveStatus.value]))

/** Keeps where the person is; a visitor only adds one to the sums of the site. */
function reached(id: string, p: number) {
  const end = p >= total.value
  if (signedIn.value) return saver.push(id, p, end)
  if (!navigator.onLine) return
  for (const finished of end ? [false, true] : [false]) {
    if (firstToday(`${id}:${finished}`, localStorage)) void api.request(COUNT_READING, { c: id, f: finished }).catch(() => undefined)
  }
}

watch(lastShown, (p) => {
  if (!chapter.value || !total.value) return
  reached(chapter.value.id, p)
  preload(p)
})

function onHide() {
  if (document.visibilityState === 'hidden') void saver.flush(true)
}

// ----- preloading (nearby pages only) ---------------------------------------------------
const preloaded = new Set<string>()
function preload(p: number) {
  const pages = chapter.value?.pages
  if (!pages) return
  const ahead = mode.value === 'vertical' ? 3 : mode.value === 'double' ? 4 : 2
  for (const n of pagesToPreload(p, pages.length, ahead, 1)) {
    const src = sources.value[n - 1]!
    if (preloaded.has(src)) continue
    preloaded.add(src)
    const img = new Image()
    img.decoding = 'async'
    img.src = src
  }
}

// ----- navigation -----------------------------------------------------------------------
const scroller = ref<HTMLElement | null>(null)
const endEl = ref<HTMLElement | null>(null)

function pageEl(p: number) {
  return scroller.value?.querySelector<HTMLElement>(`[data-page="${p}"]`) ?? null
}
function scrollToPage(p: number, smooth = true) {
  const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches
  pageEl(p)?.scrollIntoView({ behavior: smooth && !reduce ? 'smooth' : 'auto', block: 'start', inline: 'start' })
}
function scrollToEnd() {
  endEl.value?.scrollIntoView({ behavior: 'smooth' })
}

function goTo(p: number) {
  const target = clampPage(p, total.value)
  ended.value = false
  if (mode.value === 'double') current.value = spreadList.value[spreadIndex(target, total.value)]![0]!
  else if (paginated.value) current.value = target
  else scrollToPage(target)
}

function next() {
  if (mode.value === 'double') {
    const i = spreadIndex(current.value, total.value)
    if (i >= spreadList.value.length - 1) ended.value = true
    else current.value = spreadList.value[i + 1]![0]!
    return
  }
  if (current.value >= total.value) {
    if (paginated.value) ended.value = true
    else scrollToEnd()
    return
  }
  goTo(current.value + 1)
}

function prev() {
  if (ended.value) {
    ended.value = false
    return
  }
  if (mode.value === 'double') {
    const i = spreadIndex(current.value, total.value)
    if (i > 0) current.value = spreadList.value[i - 1]![0]!
    return
  }
  goTo(current.value - 1)
}

function act(a: NavAction | 'menu') {
  dismissHint()
  if (!a) return
  if (a === 'menu') return hider.toggle()
  if (a === 'first') return goTo(1)
  if (a === 'last') return goTo(total.value)
  if (a === 'next') return next()
  prev()
}

function zoom(delta: number) {
  settings.value.zoom = Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, settings.value.zoom + delta))
}

function onKey(e: KeyboardEvent) {
  if (e.target instanceof HTMLElement && ['INPUT', 'SELECT', 'TEXTAREA'].includes(e.target.tagName) && e.key !== 'Escape') return
  if (e.ctrlKey || e.metaKey || e.altKey) return
  dismissHint()
  if (e.key === 'Escape') {
    if (help.value || panel.value) return // the dialog/drawer closes itself
    return
  }
  if (help.value || report.value || comments.value) return
  const key = e.key.length === 1 ? e.key.toLowerCase() : e.key
  const shortcut: Record<string, () => void> = {
    'f': toggleFullscreen,
    'm': () => hider.toggle(),
    's': () => {
      panel.value = !panel.value
    },
    '?': () => {
      help.value = true
    },
    '+': () => zoom(ZOOM_STEP),
    '=': () => zoom(ZOOM_STEP),
    '-': () => zoom(-ZOOM_STEP),
  }
  if (shortcut[key]) {
    e.preventDefault()
    shortcut[key]()
    return
  }
  // Tab and other keys bring the interface back (focus lands on the bars)
  if (key === 'Tab') hider.show()
  // vertical mode keeps native scrolling for up/down/space
  if (mode.value === 'vertical' && [' ', 'PageDown', 'PageUp', 'Home', 'End'].includes(e.key)) return
  const a = keyToAction(e.key, dir.value)
  if (a) {
    e.preventDefault()
    act(a)
  }
}

// tap zones and swipes (paginated modes); a tap in the middle toggles the bars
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

// mouse movement shows the interface (touch uses the center tap)
let lastMove = { x: -1, y: -1 }
function onMouseMove(e: MouseEvent) {
  if (Math.abs(e.clientX - lastMove.x) + Math.abs(e.clientY - lastMove.y) < 4) return
  lastMove = { x: e.clientX, y: e.clientY }
  hider.show()
}

// scrolling forward hides the interface; the visible page is tracked
let lastScroll = 0
function onScroll() {
  const pos = mode.value === 'horizontal' ? Math.abs(scroller.value?.scrollLeft ?? 0) : window.scrollY
  hider.scrolled(pos - lastScroll)
  lastScroll = pos
}

let observer: IntersectionObserver | null = null
const endVisible = ref(false)
function observe() {
  observer?.disconnect()
  endVisible.value = false
  if (paginated.value || !scroller.value) return
  const horizontal = mode.value === 'horizontal'
  observer = new IntersectionObserver((entries) => {
    for (const en of entries) {
      const el = en.target as HTMLElement
      if (el === endEl.value) endVisible.value = en.isIntersecting
      else if (en.isIntersecting) current.value = Number(el.dataset.page)
    }
  }, {
    root: horizontal ? scroller.value : null,
    rootMargin: horizontal ? '0px -50% 0px -50%' : '-45% 0px -55% 0px',
  })
  scroller.value.querySelectorAll<HTMLElement>('[data-page]').forEach(el => observer!.observe(el))
  if (endEl.value) observer.observe(endEl.value)
}

// a new page starts at its top, even if the previous one was scrolled
watch([current, ended, mode], () => {
  if (paginated.value) window.scrollTo(0, 0)
}, { flush: 'post' })

// ----- slider: shows the page number while dragging --------------------------------------
const dragging = ref<number | null>(null)
const sliderValue = computed(() => dragging.value ?? lastShown.value)

// ----- fullscreen --------------------------------------------------------------------------
function toggleFullscreen() {
  if (isApp()) {
    fullscreen.value = !fullscreen.value
    systemBars(fullscreen.value ? 'hide' : 'show')
    return
  }
  if (!document.fullscreenElement) void document.documentElement.requestFullscreen?.().catch(() => {})
  else void document.exitFullscreen?.()
}
function onFullscreen() {
  fullscreen.value = !!document.fullscreenElement
}

// ----- failed pages: signed URLs may expire during long sessions -------------------------
async function retryPages() {
  preloaded.clear()
  await detail.refresh()
}

// ----- appearance: dark by default while reading, whatever the site theme --------------------
watch(() => settings.value.appearance, a => overrideTheme(a === 'site' ? null : a), { immediate: true })

// ----- lifecycle ---------------------------------------------------------------------------
let doubleQuery: MediaQueryList | undefined
function onDoubleQuery() {
  canDouble.value = !!doubleQuery?.matches
}

watch(chapter, async (c) => {
  if (!c) return
  const q = Number(route.query.pagina)
  const start = Number.isFinite(q) && q > 0
    ? q
    : c.readState && !c.readState.completed ? c.readState.pageNumber : 1
  current.value = clampPage(start, c.pages.length)
  if (mode.value === 'double') current.value = spreadList.value[spreadIndex(current.value, total.value)]?.[0] ?? 1
  if (c.pages.length) reached(c.id, lastShown.value)
  preload(current.value)
  hint.value = paginated.value && !localStorage.getItem(HINT_KEY)
  await nextTick()
  if (!paginated.value) scrollToPage(current.value, false)
  observe()
}, { once: true })

watch(mode, async (m, before) => {
  ended.value = false
  if (m === 'double') current.value = spreadList.value[spreadIndex(current.value, total.value)]?.[0] ?? 1
  if (before === 'double' && m === 'paged') current.value = lastShown.value
  await nextTick()
  if (!paginated.value) scrollToPage(current.value, false)
  observe()
})

onMounted(() => {
  doubleQuery = matchMedia('(min-width: 1024px) and (orientation: landscape)')
  onDoubleQuery()
  doubleQuery.addEventListener('change', onDoubleQuery)
  window.addEventListener('keydown', onKey)
  window.addEventListener('mousemove', onMouseMove, { passive: true })
  window.addEventListener('scroll', onScroll, { passive: true })
  window.addEventListener('resize', onResize, { passive: true })
  document.addEventListener('visibilitychange', onHide)
  window.addEventListener('pagehide', onHide)
  document.addEventListener('fullscreenchange', onFullscreen)
  hider.show()
})
onBeforeUnmount(() => {
  doubleQuery?.removeEventListener('change', onDoubleQuery)
  window.removeEventListener('keydown', onKey)
  window.removeEventListener('mousemove', onMouseMove)
  window.removeEventListener('scroll', onScroll)
  window.removeEventListener('resize', onResize)
  document.removeEventListener('visibilitychange', onHide)
  window.removeEventListener('pagehide', onHide)
  document.removeEventListener('fullscreenchange', onFullscreen)
  if (isApp() && fullscreen.value) systemBars('show')
  observer?.disconnect()
  hider.dispose()
  overrideTheme(null)
  release()
  void saver.flush(true)
})

/** From the settings panel: it gives way to the dialog. */
function openReport() {
  panel.value = false
  report.value = true
}
function openComments() {
  panel.value = false
  comments.value = true
}
/** Without an answer the chapter simply shows no comments. */
const space = useAsync(async () => (await api.request<{ commentSpace: CommentSpace }>(COMMENT_SPACE, { chapterId })).commentSpace)
const commentCount = computed(() => (space.data.value?.enabled ? space.data.value.count : null))
/** The answered comment, from a notice. */
const answered = computed(() => (typeof route.query.comentario === 'string' ? route.query.comentario : null))
watch(commentCount, (n, before) => {
  if (n !== null && before === null && answered.value) openComments()
})
function onCommentCount(n: number) {
  if (space.data.value) space.data.value.count = Math.max(0, space.data.value.count + n)
}
function nextChapter() {
  if (chapter.value?.next) router.push(`/ler/${chapter.value.next.id}`)
}
const progress = computed(() => (total.value ? lastShown.value / total.value : 0))
const countLabel = computed(() => (shown.value.length > 1 ? `${shown.value[0]}–${shown.value[1]}` : String(lastShown.value)))
</script>

<template>
  <div
    class="reader"
    :class="[`mode-${mode}`, { 'chrome-hidden': !chrome, 'gap': settings.gap }]"
  >
    <StateBlock
      :pending="detail.pending.value && !chapter"
      :error="detail.error.value && !chapter ? detail.error.value : null"
      :empty="!detail.pending.value && !chapter"
      @retry="detail.refresh"
    >
      <template #empty>
        <div class="unavailable">
          <h1>Capítulo indisponível</h1>
          <p>Ele pode ter sido removido ou ainda não foi publicado.</p>
          <UiButton to="/catalogo">
            Ir para o catálogo
          </UiButton>
        </div>
      </template>

      <LockedChapter
        v-if="chapter?.locked"
        :chapter="chapter"
        @open="detail.refresh"
      />
      <template v-else-if="chapter">
        <!-- thin progress line, visible even when the bars are hidden -->
        <div
          class="progress-line"
          aria-hidden="true"
        >
          <span :style="{ transform: `scaleX(${progress})` }" />
        </div>

        <!-- the bars are hidden visually only: they stay in the tab order and
             come back as soon as something inside them gets focus -->
        <div
          class="bars"
          @focusin="hider.pin('focus', true)"
          @focusout="onBarsFocusOut"
          @mouseenter="hider.pin('hover', true)"
          @mouseleave="hider.pin('hover', false)"
        >
          <header class="topbar">
            <UiButton
              v-if="chapter.work"
              :to="`/obras/${chapter.work.slug}`"
              variant="ghost"
              size="sm"
              class="btn-icon"
              aria-label="Voltar para a obra"
            >
              <ArrowLeft
                :size="18"
                aria-hidden="true"
              />
            </UiButton>
            <div class="titles">
              <strong>{{ chapter.work?.title }}</strong>
              <span>{{ chapterLabel(chapter) }}</span>
            </div>
            <span
              class="save"
              role="status"
              aria-live="polite"
            >{{ saveLabel }}</span>
            <button
              class="btn btn-ghost btn-sm btn-icon shortcuts-button"
              type="button"
              aria-label="Atalhos de teclado (?)"
              @click="help = true"
            >
              <Keyboard
                :size="18"
                aria-hidden="true"
              />
            </button>
            <button
              class="btn btn-ghost btn-sm btn-icon"
              type="button"
              :aria-pressed="fullscreen"
              aria-label="Tela cheia (F)"
              @click="toggleFullscreen"
            >
              <component
                :is="fullscreen ? Minimize : Maximize"
                :size="18"
                aria-hidden="true"
              />
            </button>
            <button
              class="btn btn-sm settings-button"
              type="button"
              :aria-expanded="panel"
              @click="panel = !panel"
            >
              <Settings2
                :size="16"
                aria-hidden="true"
              />
              <span class="settings-label">Ajustes</span>
            </button>
          </header>

          <footer
            v-if="total"
            class="bottombar"
          >
            <UiButton
              v-if="chapter.previous"
              :to="`/ler/${chapter.previous.id}`"
              variant="ghost"
              size="sm"
              class="chapter-link"
            >
              <span aria-hidden="true">«</span>
              <span class="sr-only">Capítulo anterior:</span>
              Cap. {{ chapter.previous.displayNumber }}
            </UiButton>
            <button
              class="btn btn-ghost btn-sm btn-icon"
              type="button"
              aria-label="Página anterior"
              @click="act(dir === 'rtl' ? 'next' : 'prev')"
            >
              <ChevronLeft
                :size="18"
                aria-hidden="true"
              />
            </button>
            <div class="slider-wrap">
              <label
                class="sr-only"
                for="pagina"
              >Página</label>
              <span
                v-if="dragging !== null"
                class="bubble"
                aria-hidden="true"
              >Página {{ dragging }}</span>
              <input
                id="pagina"
                class="slider"
                type="range"
                min="1"
                :max="total"
                :value="sliderValue"
                :dir="dir"
                :aria-valuetext="`Página ${sliderValue} de ${total}`"
                @input="dragging = Number(($event.target as HTMLInputElement).value)"
                @change="goTo(Number(($event.target as HTMLInputElement).value)); dragging = null"
                @blur="dragging = null"
              >
            </div>
            <span class="count">{{ countLabel }} / {{ total }}</span>
            <button
              class="btn btn-ghost btn-sm btn-icon"
              type="button"
              aria-label="Próxima página"
              @click="act(dir === 'rtl' ? 'prev' : 'next')"
            >
              <ChevronRight
                :size="18"
                aria-hidden="true"
              />
            </button>
            <UiButton
              v-if="chapter.next"
              :to="`/ler/${chapter.next.id}`"
              variant="ghost"
              size="sm"
              class="chapter-link"
            >
              <span class="sr-only">Próximo capítulo:</span>
              Cap. {{ chapter.next.displayNumber }}
              <span aria-hidden="true">»</span>
            </UiButton>
          </footer>
        </div>

        <UiDrawer
          v-model:open="panel"
          title="Ajustes de leitura"
          :modal="false"
        >
          <ReaderSettings
            :mode="mode"
            :direction="dir"
            :can-double="canDouble"
          />
          <div class="chapter-actions">
            <UiButton
              v-if="commentCount !== null"
              variant="ghost"
              size="sm"
              :icon="MessageCircle"
              @click="openComments"
            >
              {{ commentCount ? `Comentários (${commentCount})` : 'Comentários' }}
            </UiButton>
            <UiButton
              variant="ghost"
              size="sm"
              :icon="Flag"
              @click="openReport"
            >
              Relatar problema neste capítulo
            </UiButton>
          </div>
        </UiDrawer>

        <CommentsDrawer
          v-if="space.data.value?.enabled"
          v-model:open="comments"
          :place="{ chapterId }"
          :space="space.data.value"
          :first="answered"
          @count="onCommentCount"
        />

        <ReportDialog
          v-model:open="report"
          :chapter="chapter"
          :current-page="lastShown"
        />

        <UiDialog
          v-model:open="help"
          title="Atalhos de teclado"
        >
          <dl class="shortcuts">
            <div
              v-for="s in SHORTCUTS"
              :key="s.label"
            >
              <dt>
                <kbd
                  v-for="k in s.keys"
                  :key="k"
                >{{ k }}</kbd>
              </dt>
              <dd>{{ s.label }}</dd>
            </div>
          </dl>
          <p class="hint">
            No celular: toque nas laterais para virar a página e no centro
            para mostrar ou ocultar os controles.
          </p>
        </UiDialog>

        <div
          v-if="!total"
          class="unavailable"
        >
          <p>Este capítulo ainda não tem páginas.</p>
        </div>

        <!-- paged and double pages -->
        <div
          v-else-if="paginated"
          class="stage"
          :dir="dir"
          @pointerdown="onPointerDown"
          @pointerup="onPointerUp"
        >
          <template v-if="!ended">
            <ReaderPage
              v-for="n in shown"
              :key="`${n}-${chapter.pages[n - 1]!.image.url}`"
              :image="chapter.pages[n - 1]!.image"
              :src="sources[n - 1]!"
              :number="n"
              :total="total"
              :img-style="imgStyle"
              eager
              @retry="retryPages"
            />
          </template>
          <div
            v-else
            class="end"
            dir="ltr"
            @pointerup.stop
          >
            <ReaderEnd
              :chapter="chapter"
              :active="ended"
              :auto-advance="settings.autoAdvance"
              :comments="commentCount"
              :promo="promo"
              @next="nextChapter"
              @report="openReport"
              @comments="openComments"
            />
          </div>
          <div
            v-if="hint"
            class="hint-zones"
            aria-hidden="true"
          >
            <span>{{ dir === 'rtl' ? 'Próxima' : 'Anterior' }}</span>
            <span>Mostrar controles</span>
            <span>{{ dir === 'rtl' ? 'Anterior' : 'Próxima' }}</span>
          </div>
        </div>

        <!-- vertical / horizontal: continuous scrolling -->
        <div
          v-else
          ref="scroller"
          class="strip"
          :dir="mode === 'horizontal' ? dir : 'ltr'"
          @scroll.passive="onScroll"
          @click="hider.toggle()"
        >
          <ReaderPage
            v-for="(p, i) in chapter.pages"
            :key="`${p.number}-${p.image.url}`"
            :image="p.image"
            :src="sources[i]!"
            :number="p.number"
            :total="total"
            :img-style="imgStyle"
            :eager="Math.abs(p.number - current) <= 2"
            @retry="retryPages"
          />
          <div
            ref="endEl"
            class="end"
            dir="ltr"
            @click.stop
          >
            <ReaderEnd
              :chapter="chapter"
              :active="endVisible"
              :auto-advance="settings.autoAdvance"
              :comments="commentCount"
              :promo="promo"
              @next="nextChapter"
              @report="openReport"
              @comments="openComments"
            />
          </div>
        </div>
      </template>
    </StateBlock>
  </div>
</template>

<style scoped>
.reader {
  --reader-bar: calc(3.5rem + env(safe-area-inset-top));
  --reader-foot: calc(3rem + env(safe-area-inset-bottom));
  /* room for one page: `cqi` is the width of .strip/.stage without scrollbars */
  --page-w: 100cqi;
  --page-h: calc(100dvh - var(--reader-bar));
  min-height: 100dvh;
  background: var(--reader-bg);
  color: var(--fg);
}

.chapter-actions {
  display: grid;
  justify-items: start;
  margin-top: var(--space-4);
}

.unavailable {
  display: grid;
  place-content: center;
  justify-items: center;
  gap: var(--space-3);
  min-height: 100dvh;
  padding: var(--space-6);
  text-align: center;
}

.progress-line {
  position: fixed;
  inset: 0 0 auto;
  z-index: calc(var(--z-header) + 1);
  height: var(--space-0-5);
  background: color-mix(in srgb, var(--fg) 12%, transparent);
  pointer-events: none;
}

.progress-line span {
  display: block;
  height: 100%;
  background: var(--accent);
  transform-origin: left;
  transition: transform var(--duration-base) var(--ease-out);
}

/* translucent bars; pages start below the top bar and only go under it when
   the reader scrolls. Showing or hiding the bars never moves the pages. */
.topbar,
.bottombar {
  position: fixed;
  left: 0;
  right: 0;
  z-index: var(--z-header);
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-3);
  background: color-mix(in srgb, var(--surface) 82%, transparent);
  backdrop-filter: blur(12px) saturate(1.2);
  transition: transform var(--duration-base) var(--ease-out), opacity var(--duration-base) var(--ease-out);
}

.topbar {
  top: 0;
  height: var(--reader-bar);
  padding-block: env(safe-area-inset-top) 0;
  border-bottom: var(--border-width) solid var(--border);
}

.bottombar {
  bottom: 0;
  height: var(--reader-foot);
  padding-block: 0 env(safe-area-inset-bottom);
  border-top: var(--border-width) solid var(--border);
}

.chrome-hidden .topbar {
  transform: translateY(-100%);
  opacity: 0;
  pointer-events: none;
}

.chrome-hidden .bottombar {
  transform: translateY(100%);
  opacity: 0;
  pointer-events: none;
}

.titles {
  display: grid;
  flex: 1;
  min-width: 0;
  line-height: var(--leading-snug);
}

.titles > * {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.titles span {
  font-size: var(--text-sm);
  color: var(--muted);
}

.save {
  font-size: var(--text-xs);
  color: var(--muted);
}

.slider-wrap {
  position: relative;
  flex: 1;
  min-width: var(--space-16);
  display: flex;
}

.slider {
  width: 100%;
  accent-color: var(--accent);
}

.bubble {
  position: absolute;
  bottom: calc(100% + var(--space-2));
  left: 50%;
  transform: translateX(-50%);
  padding: var(--space-1) var(--space-2);
  border-radius: var(--radius-sm);
  background: var(--fg);
  color: var(--bg);
  font-size: var(--text-sm);
  font-weight: var(--weight-semibold);
  white-space: nowrap;
}

.count {
  font-variant-numeric: tabular-nums;
  font-size: var(--text-sm);
  white-space: nowrap;
}

.shortcuts {
  display: grid;
  gap: var(--space-2);
  margin: 0;
}

.shortcuts div {
  display: grid;
  grid-template-columns: 9rem 1fr;
  gap: var(--space-3);
  align-items: center;
}

.shortcuts dt {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1);
}

.shortcuts dd {
  margin: 0;
}

kbd {
  padding: var(--space-0-5) var(--space-1-5);
  border: var(--border-width) solid var(--border-strong);
  border-bottom-width: 2px;
  border-radius: var(--radius-sm);
  background: var(--surface-2);
  font-family: var(--font-mono);
  font-size: var(--text-xs);
}

.hint {
  margin: var(--space-4) 0 0;
  color: var(--muted);
  font-size: var(--text-sm);
}

.end {
  margin: var(--space-16) auto;
  width: min(26rem, 90vw);
  padding: var(--space-6);
  border-radius: var(--radius-xl);
  background: var(--surface);
  border: var(--border-width) solid var(--border);
  box-shadow: var(--shadow-lg);
  flex: 0 0 auto;
}

.strip,
.stage {
  box-sizing: border-box;
  padding-top: var(--reader-bar);
  container-type: inline-size;
}

/* page by page and sideways: the bottom bar has its own room too */
.mode-paged,
.mode-double,
.mode-horizontal {
  --page-h: calc(100dvh - var(--reader-bar) - var(--reader-foot));
}

.stage,
.mode-horizontal .strip {
  padding-bottom: var(--reader-foot);
}

/* vertical: one column; `safe` keeps zoomed pages reachable by scrolling */
.mode-vertical .strip {
  display: grid;
  justify-items: safe center;
}

.mode-vertical .strip :deep(.reader-page) {
  scroll-margin-top: var(--reader-bar);
}

.gap .strip :deep(.reader-page) {
  margin-bottom: var(--space-3);
}

/* horizontal */
.mode-horizontal .strip {
  display: flex;
  height: 100dvh;
  overflow: auto hidden;
  scrollbar-width: none; /* the slider shows the position; a scrollbar would cut the pages */
  scroll-snap-type: x mandatory;
  align-items: center;
}

.mode-horizontal .strip :deep(.reader-page) {
  scroll-snap-align: center;
  flex: 0 0 auto;
  max-width: 100%;
  height: 100%;
  /* pages larger than the screen scroll inside their own box */
  overflow: auto;
  align-items: safe center;
  justify-content: safe center;
}

.gap.mode-horizontal .strip :deep(.reader-page) {
  margin: 0 var(--space-2);
}

.mode-horizontal .end {
  margin: auto var(--space-8);
}

/* paged and double: the whole spread centered */
.stage {
  position: relative;
  display: flex;
  justify-content: safe center;
  align-items: safe center;
  min-height: 100dvh;
  overflow: auto;
  touch-action: pan-y pinch-zoom;
  cursor: pointer;
}

.mode-double {
  --page-w: 50cqi;
}

.gap .stage {
  gap: var(--space-2);
}

.gap.mode-double {
  --page-w: calc(50cqi - var(--space-1));
}

.hint-zones {
  position: fixed;
  inset: 0;
  z-index: var(--z-raised);
  display: grid;
  grid-template-columns: 35fr 30fr 35fr;
  pointer-events: none;
  animation: ui-fade-in var(--duration-slow) var(--ease-out);
}

.hint-zones span {
  display: grid;
  place-items: center;
  border: 2px dashed color-mix(in srgb, var(--fg) 35%, transparent);
  background: color-mix(in srgb, var(--bg) 55%, transparent);
  color: var(--fg);
  font-weight: var(--weight-semibold);
  text-align: center;
  padding: var(--space-4);
}

@media (width < 640px) {
  .save,
  .chapter-link {
    display: none;
  }
}

/* phones: the room goes to the title, and the buttons get easier to tap */
@media (width < 480px) {
  .bars {
    --control-h-sm: 2.5rem;
  }

  .topbar,
  .bottombar {
    gap: var(--space-1);
    padding-inline: var(--space-2);
  }

  .shortcuts-button {
    display: none;
  }

  .settings-button {
    width: var(--control-h-sm);
    padding: 0;
    border-color: transparent;
    background: none;
  }

  /* the label stays for screen readers */
  .settings-label {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
}

@media (prefers-reduced-motion: reduce) {
  .topbar,
  .bottombar,
  .progress-line span {
    transition: none;
  }
}
</style>
