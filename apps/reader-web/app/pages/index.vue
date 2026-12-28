<script setup lang="ts">
import { CalendarDays } from 'lucide-vue-next'
import { GENRE_WORKS, HOME, HOME_COLLECTIONS } from '~/graphql/operations'
import { resumeTarget, type ChapterRef, type CollectionRail, type FeaturedWork, type Term, type WorkCard } from '~/graphql/types'

useHead({ title: 'Mangytoons — mangás, manhwas e manhuas' })
const api = useApi()
const { signedIn } = useSession()
const { adFor } = useAds()

interface HomeData {
  featured: FeaturedWork[]
  genres: Term[]
  latest: { nodes: WorkCard[] }
  popular: { nodes: WorkCard[] }
  soon: { scheduledAt: string }[]
  recommendations?: { wasRead: boolean, because: { title: string }, work: WorkCard }[]
  continueReading?: { pageNumber: number, completed: boolean, chapter: (ChapterRef & { pageCount: number, next: ChapterRef | null }) | null, work: WorkCard | null }[]
}

const { data, error, pending, refresh } = useAsync(
  async () => {
    const [home, promo] = await Promise.all([api.request<HomeData>(HOME, { signedIn: signedIn.value }), adFor('HOME')])
    return { ...home, promo }
  },
  { watch: [signedIn], key: 'home' },
)

const continueItems = computed(() =>
  (data.value?.continueReading ?? []).flatMap((c) => {
    const target = resumeTarget(c)
    if (!c.work || !c.chapter || !target) return []
    const subtitle = target.page
      ? `Cap. ${target.chapter.displayNumber} · pág. ${target.page}/${c.chapter.pageCount}`
      : c.completed && target.chapter.id !== c.chapter.id
        ? `Próximo: cap. ${target.chapter.displayNumber}`
        : `Cap. ${target.chapter.displayNumber} · lido`
    // a finished chapter with a next one starts that one from zero
    const progress = target.chapter.id === c.chapter.id ? progressRatio(c.pageNumber, c.chapter.pageCount, c.completed) : 0
    return [{ id: c.work.id, work: c.work, to: `/ler/${target.chapter.id}`, subtitle, progress }]
  }),
)
const suggestions = computed(() => (data.value?.recommendations ?? []).map(r => ({
  id: r.work.id, work: r.work, why: `Porque você ${r.wasRead ? 'leu' : 'guardou'} ${r.because.title}`,
})))
const resume = computed(() => Object.fromEntries(continueItems.value.map(c => [c.id, c.to])))

// extra rails: without them the home page is still complete, so a failure is not shown
const collections = useAsync(() => api.request<{ collections: CollectionRail[] }>(HOME_COLLECTIONS))

// genre spotlight: the main genre of the top featured work
const spotlightGenre = computed(() => data.value?.featured[0]?.genres[0] ?? null)
const spotlight = useAsync(
  () => spotlightGenre.value
    ? api.request<{ works: { nodes: WorkCard[] } }>(GENRE_WORKS, { genre: spotlightGenre.value.id })
    : Promise.resolve(null),
  { watch: [spotlightGenre] },
)
const spotlightWorks = computed(() => spotlight.data.value?.works.nodes ?? [])
</script>

<template>
  <div class="home">
    <div
      v-if="pending && !data"
      class="loading"
      role="status"
    >
      <span class="sr-only">Carregando…</span>
      <UiSkeleton
        class="hero-skeleton"
        height="24rem"
        radius="lg"
      />
      <div
        v-for="n in 2"
        :key="n"
        class="rail-skeleton"
      >
        <UiSkeleton
          width="12rem"
          height="1.5rem"
        />
        <div class="covers">
          <UiSkeleton
            v-for="c in 6"
            :key="c"
            class="cover-skeleton"
            height="auto"
            radius="md"
          />
        </div>
      </div>
    </div>

    <StateBlock
      v-else
      :error="error"
      @retry="refresh"
    >
      <HeroCarousel
        v-if="data?.featured.length"
        :works="data.featured"
        :resume="resume"
      />

      <WorkRail
        v-if="continueItems.length"
        title="Continuar lendo"
        heading-id="h-continuar"
        :items="continueItems"
        more-to="/biblioteca?aba=historico"
        more-label="Histórico"
        size="wide"
      >
        <template #item="{ item }">
          <WorkCard
            :work="item.work"
            :to="item.to"
            :subtitle="item.subtitle"
            :progress="item.progress"
            variant="wide"
          />
        </template>
      </WorkRail>

      <WorkRail
        title="Novos capítulos"
        heading-id="h-novos"
        :items="data?.latest.nodes ?? []"
        more-to="/catalogo?ordem=LATEST_CHAPTER"
      >
        <template #item="{ item }">
          <WorkCard :work="item" />
        </template>
      </WorkRail>

      <p
        v-if="data?.soon.length"
        class="soon"
      >
        <NuxtLink to="/calendario">
          <CalendarDays
            :size="18"
            aria-hidden="true"
          />
          {{ data.soon.length === 1 ? '1 capítulo sai' : `${data.soon.length} capítulos saem` }} nos próximos 7 dias: ver o calendário
        </NuxtLink>
      </p>

      <AdSlot
        class="promo"
        :ads="data?.promo ?? null"
        position="HOME"
      />

      <WorkRail
        v-for="c in collections.data.value?.collections ?? []"
        :key="c.id"
        :title="c.title"
        :heading-id="`h-colecao-${c.id}`"
        :items="c.works"
        :more-to="`/colecoes/${c.slug}`"
      >
        <template #item="{ item }">
          <WorkCard :work="item" />
        </template>
      </WorkRail>

      <WorkRail
        v-if="suggestions.length"
        title="Para você"
        heading-id="h-para-voce"
        :items="suggestions"
        more-to="/perfil#sugestoes"
        more-label="Ajustar"
      >
        <template #item="{ item }">
          <WorkCard
            :work="item.work"
            :subtitle="item.why"
          />
        </template>
      </WorkRail>

      <WorkRail
        title="Populares"
        heading-id="h-populares"
        :items="data?.popular.nodes ?? []"
        more-to="/catalogo?ordem=POPULAR"
      >
        <template #item="{ item }">
          <WorkCard :work="item" />
        </template>
      </WorkRail>

      <WorkRail
        v-if="spotlightGenre && spotlightWorks.length > 1"
        :title="`Em alta em ${spotlightGenre.name}`"
        heading-id="h-genero"
        :items="spotlightWorks"
        :more-to="`/catalogo?genero=${spotlightGenre.id}&ordem=POPULAR`"
      >
        <template #item="{ item }">
          <WorkCard :work="item" />
        </template>
      </WorkRail>

      <section
        v-if="data?.genres.length"
        class="genres"
        aria-labelledby="h-explorar"
      >
        <h2 id="h-explorar">
          Explorar por gênero
        </h2>
        <ul class="genre-list">
          <li
            v-for="g in data.genres"
            :key="g.id"
          >
            <UiChip :to="`/catalogo?genero=${g.id}`">
              {{ g.name }}
            </UiChip>
          </li>
        </ul>
      </section>
    </StateBlock>
  </div>
</template>

<style scoped>
.promo {
  margin-bottom: var(--space-10);
}

.soon {
  margin: 0 0 var(--space-8);
}

.soon a {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  min-height: var(--control-h);
}

.rail-skeleton {
  display: grid;
  gap: var(--space-3);
  margin-top: var(--space-10);
}

.hero-skeleton {
  display: block;
}

.covers {
  display: grid;
  grid-auto-flow: column;
  grid-auto-columns: clamp(8.5rem, 36vw, 11rem);
  gap: var(--space-4);
  overflow: hidden;
}

.cover-skeleton {
  aspect-ratio: 2 / 3;
}

.genres h2 {
  margin: 0 0 var(--space-3);
  font-size: var(--text-xl);
}

.genre-list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}
</style>
