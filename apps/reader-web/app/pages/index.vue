<script setup lang="ts">
import { HOME } from '~/graphql/operations'
import { resumeTarget, type ChapterRef, type WorkCard } from '~/graphql/types'

useHead({ title: 'Mangytoons — mangás, manhwas e manhuas' })
const api = useApi()
const { signedIn } = useSession()

interface HomeData {
  latest: { nodes: WorkCard[] }
  popular: { nodes: WorkCard[] }
  recommendedWorks?: WorkCard[]
  continueReading?: { pageNumber: number, completed: boolean, chapter: (ChapterRef & { pageCount: number, next: ChapterRef | null }) | null, work: WorkCard | null }[]
}

const { data, error, pending, refresh } = useAsync(
  () => api.request<HomeData>(HOME, { signedIn: signedIn.value }),
  { watch: [signedIn] },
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
    return [{ work: c.work, to: `/ler/${target.chapter.id}`, subtitle }]
  }),
)
</script>

<template>
  <div>
    <StateBlock
      :pending="pending && !data"
      :error="error"
      @retry="refresh"
    >
      <section
        v-if="continueItems.length"
        class="section"
        aria-labelledby="h-continuar"
      >
        <div class="section-head">
          <h2 id="h-continuar">
            Continuar lendo
          </h2>
          <NuxtLink to="/biblioteca?aba=historico">Histórico</NuxtLink>
        </div>
        <ul class="strip">
          <li
            v-for="c in continueItems"
            :key="c.work.id"
          >
            <WorkCard
              :work="c.work"
              :to="c.to"
              :subtitle="c.subtitle"
            />
          </li>
        </ul>
      </section>

      <section
        class="section"
        aria-labelledby="h-novos"
      >
        <div class="section-head">
          <h2 id="h-novos">
            Novos capítulos
          </h2>
          <NuxtLink to="/catalogo?ordem=LATEST_CHAPTER">Ver todos</NuxtLink>
        </div>
        <WorkGrid :works="data?.latest.nodes ?? []" />
      </section>

      <section
        v-if="data?.recommendedWorks?.length"
        class="section"
        aria-labelledby="h-recomendados"
      >
        <h2 id="h-recomendados">
          Recomendados para você
        </h2>
        <WorkGrid :works="data.recommendedWorks" />
      </section>

      <section
        class="section"
        aria-labelledby="h-populares"
      >
        <div class="section-head">
          <h2 id="h-populares">
            Populares
          </h2>
          <NuxtLink to="/catalogo?ordem=POPULAR">Ver todos</NuxtLink>
        </div>
        <WorkGrid :works="data?.popular.nodes ?? []" />
      </section>
    </StateBlock>
  </div>
</template>

<style scoped>
.strip {
  list-style: none;
  margin: 0;
  padding: 0 0 0.5rem;
  display: grid;
  grid-auto-flow: column;
  grid-auto-columns: minmax(130px, 150px);
  gap: 1rem;
  overflow-x: auto;
  scroll-snap-type: x mandatory;
}

.strip > li {
  scroll-snap-align: start;
}
</style>
