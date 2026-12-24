<script setup lang="ts">
import { ArrowDownUp, Check, LockKeyhole, LockKeyholeOpen, Search } from 'lucide-vue-next'
import { CAN_DOWNLOAD, WORK_CHAPTERS } from '~/graphql/operations'
import type { ChapterListItem, Connection } from '~/graphql/types'
import type { VolumeRef } from '~/utils/chapters'

/**
 * Chapters of a work: newest or oldest first, a field to jump to a number or
 * find a title, groups per volume, and marks for read, new and the chapter
 * the reader is on.
 */
const props = defineProps<{
  workId: string
  volumes: VolumeRef[]
  /** chapter "continue reading" points to */
  currentId?: string | null
}>()

const api = useApi()
const descending = ref(true)
const chapters = ref<ChapterListItem[]>([])
const total = ref(0)
const cursor = ref<string | null>(null)
const hasMore = ref(false)
const loadingMore = ref(false)
const moreError = ref<unknown>(null)
const query = ref('')

type Page = { work: { chapters: Connection<ChapterListItem> } }
const fetchPage = (after: string | null) =>
  api.request<Page>(WORK_CHAPTERS, { id: props.workId, descending: descending.value, after })

const first = useAsync(async () => {
  const d = await fetchPage(null)
  chapters.value = d.work.chapters.nodes
  total.value = d.work.chapters.totalCount
  cursor.value = d.work.chapters.pageInfo.endCursor
  hasMore.value = d.work.chapters.pageInfo.hasNextPage
  return true
}, { watch: [() => props.workId, descending] })

async function loadMore() {
  loadingMore.value = true
  moreError.value = null
  try {
    const d = await fetchPage(cursor.value)
    chapters.value.push(...d.work.chapters.nodes)
    cursor.value = d.work.chapters.pageInfo.endCursor
    hasMore.value = d.work.chapters.pageInfo.hasNextPage
  }
  catch (e) {
    moreError.value = e
  }
  finally {
    loadingMore.value = false
  }
}

/** Subscribers keep chapters to read offline. */
const { signedIn } = useSession()
const canDownload = useAsync(async () => signedIn.value && (await api.request<{ canDownload: boolean }>(CAN_DOWNLOAD, { w: props.workId })).canDownload, { watch: [signedIn, () => props.workId] })

// searching needs every chapter: load the remaining pages once
watch(query, async (q) => {
  while (q.trim() && hasMore.value && !loadingMore.value && !moreError.value) await loadMore()
})

const visible = computed(() => chapters.value.filter(c => matchesChapter(c, query.value)))
const groups = computed(() => groupByVolume(visible.value, props.volumes))

function fullDate(iso: string | null) {
  return iso ? new Date(iso).toLocaleString('pt-BR', { dateStyle: 'long', timeStyle: 'short' }) : ''
}
</script>

<template>
  <section
    class="chapter-list"
    aria-labelledby="h-capitulos"
  >
    <div class="head">
      <h2 id="h-capitulos">
        Capítulos <span class="count">{{ total }}</span>
      </h2>
      <div class="tools">
        <div class="find">
          <label
            class="sr-only"
            for="ir-capitulo"
          >Ir para o capítulo</label>
          <Search
            class="find-icon"
            :size="16"
            aria-hidden="true"
          />
          <input
            id="ir-capitulo"
            v-model="query"
            class="input input-sm"
            type="search"
            inputmode="search"
            maxlength="100"
            placeholder="Nº ou título"
          >
        </div>
        <button
          class="btn btn-ghost btn-sm"
          type="button"
          @click="descending = !descending"
        >
          <ArrowDownUp
            :size="16"
            aria-hidden="true"
          />
          {{ descending ? 'Mais recentes primeiro' : 'Mais antigos primeiro' }}
        </button>
        <DownloadMany
          v-if="canDownload.data.value && total > 1"
          :work-id="workId"
        />
      </div>
    </div>

    <p
      class="sr-only"
      aria-live="polite"
    >
      <template v-if="query.trim()">
        {{ visible.length }} {{ visible.length === 1 ? 'capítulo encontrado' : 'capítulos encontrados' }}
      </template>
    </p>

    <div
      v-if="first.pending.value && !chapters.length"
      class="rows"
      aria-hidden="true"
    >
      <UiSkeleton
        v-for="n in 5"
        :key="n"
        height="3.25rem"
        radius="md"
      />
    </div>
    <StateBlock
      v-else-if="first.error.value"
      :error="first.error.value"
      @retry="first.refresh"
    />
    <UiEmptyState
      v-else-if="!chapters.length"
      compact
      title="Nenhum capítulo publicado ainda"
      description="Adicione a obra à biblioteca para acompanhar as novidades."
    />
    <UiEmptyState
      v-else-if="!visible.length"
      compact
      :title="`Nenhum capítulo corresponde a “${query.trim()}”`"
    >
      <UiButton
        size="sm"
        @click="query = ''"
      >
        Mostrar todos
      </UiButton>
    </UiEmptyState>
    <template v-else>
      <div
        v-for="g in groups"
        :key="g.key"
        class="group"
      >
        <h3
          v-if="g.label"
          class="volume"
        >
          {{ g.label }}
        </h3>
        <ol class="chapters">
          <li
            v-for="c in g.chapters"
            :key="c.id"
          >
            <NuxtLink
              :to="`/ler/${c.id}`"
              class="chapter"
              :class="{ read: c.readState?.completed, current: c.id === currentId }"
              :aria-current="c.id === currentId ? 'step' : undefined"
            >
              <span class="name">{{ chapterLabel(c) }}<span
                v-if="c.groups.length"
                class="credit"
              ><span class="sr-only">, traduzido por </span>{{ groupNames(c.groups) }}</span></span>
              <span class="marks">
                <span
                  v-if="c.id === currentId"
                  class="badge badge-accent"
                >
                  {{ c.readState && !c.readState.completed ? `Continuar · pág. ${c.readState.pageNumber}/${c.pageCount}` : 'Próximo' }}
                </span>
                <span
                  v-else-if="c.readState?.completed"
                  class="read-mark"
                >
                  <Check
                    :size="14"
                    aria-hidden="true"
                  /> Lido
                </span>
                <span
                  v-else-if="c.readState"
                  class="subtle"
                >Pág. {{ c.readState.pageNumber }}/{{ c.pageCount }}</span>
                <span
                  v-if="c.paid"
                  class="badge"
                  :title="c.freeAt ? `Grátis para todos em ${fullDate(c.freeAt)}` : undefined"
                ><component
                  :is="c.locked ? LockKeyhole : LockKeyholeOpen"
                  :size="12"
                  aria-hidden="true"
                /> {{ !c.locked ? 'Liberado' : c.coins ? coins(c.coins) : 'Assinantes' }}</span>
                <span
                  v-if="!c.readState && isRecent(c.publishedAt)"
                  class="badge badge-solid"
                >Novo</span>
                <time
                  v-if="c.publishedAt"
                  class="when"
                  :datetime="c.publishedAt"
                  :title="fullDate(c.publishedAt)"
                >{{ relativeTime(c.publishedAt) }}</time>
              </span>
            </NuxtLink>
            <DownloadButton
              v-if="canDownload.data.value"
              :id="c.id"
              :label="chapterLabel(c)"
            />
          </li>
        </ol>
      </div>
      <div
        v-if="hasMore || moreError"
        class="more"
      >
        <p
          v-if="moreError"
          class="field-error"
          role="alert"
        >
          {{ errorMessage(moreError) }}
        </p>
        <UiButton
          :loading="loadingMore"
          @click="loadMore"
        >
          Mais capítulos
        </UiButton>
      </div>
    </template>
  </section>
</template>

<style scoped>
.head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3) var(--space-4);
  margin-bottom: var(--space-4);
}

.head h2 {
  margin: 0;
  font-size: var(--text-xl);
}

.count {
  margin-left: var(--space-1);
  color: var(--muted);
  font-family: var(--font-sans);
  font-size: var(--text-base);
  font-weight: var(--weight-medium);
}

.tools {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-2);
}

.find {
  position: relative;
}

.find-icon {
  position: absolute;
  left: var(--space-3);
  top: 50%;
  transform: translateY(-50%);
  color: var(--muted);
  pointer-events: none;
}

.find .input {
  width: 12rem;
  padding-left: var(--space-8);
}

.rows {
  display: grid;
  gap: var(--space-2);
}

.group + .group {
  margin-top: var(--space-5);
}

.volume {
  margin: 0 0 var(--space-2);
  font-size: var(--text-sm);
  font-family: var(--font-sans);
  font-weight: var(--weight-semibold);
  color: var(--muted);
  text-transform: uppercase;
  letter-spacing: var(--tracking-wide);
}

.chapters {
  list-style: none;
  margin: 0;
  padding: 0;
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-lg);
  overflow: hidden;
  background: var(--surface);
}

.chapters li {
  display: flex;
  align-items: center;
}

.chapters li + li {
  border-top: var(--border-width) solid var(--border);
}

.chapter {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-4);
  min-height: var(--control-h-lg);
  padding: var(--space-3) var(--space-4);
  color: var(--fg);
  text-decoration: none;
  transition: background var(--duration-fast) var(--ease-out);
}

.chapter:hover {
  background: var(--surface-2);
}

.chapter:focus-visible {
  outline: 2px solid var(--focus);
  outline-offset: -2px;
}

.chapter.current {
  position: relative;
  background: var(--accent-soft);
}

.chapter.current::before {
  content: '';
  position: absolute;
  inset: 0 auto 0 0;
  width: var(--space-1);
  background: var(--accent);
}

.name {
  min-width: 0;
  font-weight: var(--weight-medium);
  overflow-wrap: anywhere;
}

.credit {
  display: block;
  color: var(--muted);
  font-size: var(--text-sm);
  font-weight: var(--weight-regular);
}

.chapter.read .name {
  color: var(--muted);
}

.marks {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-shrink: 0;
  font-size: var(--text-sm);
}

.read-mark {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  color: var(--muted);
}

.when {
  color: var(--muted);
  white-space: nowrap;
}

.more {
  display: grid;
  justify-items: center;
  gap: var(--space-2);
  margin-top: var(--space-4);
}

@media (width < 640px) {
  .tools,
  .find,
  .find .input {
    width: 100%;
  }

  .chapter {
    flex-wrap: wrap;
    gap: var(--space-1) var(--space-3);
  }
}
</style>
