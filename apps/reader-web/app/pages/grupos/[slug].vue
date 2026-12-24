<script setup lang="ts">
import { Bell, BellOff, ExternalLink, Flag, Share2 } from 'lucide-vue-next'
import { CATALOG, FOLLOW_GROUP, GROUP, GROUP_CHAPTERS } from '~/graphql/operations'
import type { ChapterRef, Connection, GroupPage, Image, WorkCard } from '~/graphql/types'

const api = useApi()
const route = useRoute()
const { signedIn } = useSession()
const share = useShare()
const toast = useUiToast()
const slug = computed(() => String(route.params.slug))
const { data: group, error, pending, refresh } = useAsync(async () =>
  (await api.request<{ group: GroupPage | null }>(GROUP, { slug: slug.value })).group, { watch: [slug, signedIn] })
useHead({ title: () => `${group.value?.name ?? 'Grupo'} — Mangytoons` })

interface Released extends ChapterRef { publishedAt: string | null, work: { title: string, slug: string, cover: Image | null } | null }
const EMPTY: Connection<Released> = { nodes: [], totalCount: 0, pageInfo: { hasNextPage: false, endCursor: null } }
const chapters = useMore<Released>(async after =>
  (await api.request<{ group: { chapters: Connection<Released> } | null }>(GROUP_CHAPTERS, { slug: slug.value, after })).group?.chapters ?? EMPTY, [slug])
const works = useAsync(async () => {
  if (!group.value) return null
  return (await api.request<{ works: Connection<WorkCard> }>(CATALOG, { filter: { groupId: group.value.id }, sort: 'LATEST_CHAPTER' })).works
}, { watch: [() => group.value?.id] })

const busy = ref(false)
async function toggleFollow() {
  if (!signedIn.value) return void navigateTo({ path: '/entrar', query: { next: route.fullPath } })
  if (busy.value) return
  busy.value = true
  try {
    const d = await api.request<{ followGroup: { followerCount: number, following: boolean } }>(FOLLOW_GROUP, { id: group.value!.id, f: !group.value!.following })
    Object.assign(group.value!, d.followGroup)
  }
  catch (e) {
    toast.push({ title: 'Não foi possível salvar', description: errorMessage(e), tone: 'danger' })
  }
  busy.value = false
}
const reporting = ref(false)
const followers = computed(() => (group.value?.followerCount === 1 ? '1 seguidor' : `${group.value?.followerCount ?? 0} seguidores`))
</script>

<template>
  <StateBlock
    :pending="pending && !group"
    :error="error"
    :empty="!pending && !group"
    @retry="refresh"
  >
    <template #empty>
      <h1 class="sr-only">
        Grupo não encontrado
      </h1>
      <UiEmptyState
        title="Grupo não encontrado"
        description="Ele pode ter mudado de nome ou saído do site."
      >
        <UiButton to="/grupos">
          Ver os grupos
        </UiButton>
      </UiEmptyState>
    </template>
    <div
      v-if="group"
      class="page"
    >
      <header class="head">
        <GroupLogo
          :name="group.name"
          :logo="group.logo"
          size="lg"
        />
        <div class="who">
          <h1>{{ group.name }}</h1>
          <p class="muted">
            {{ groupTotals(group) }} · {{ followers }}
          </p>
          <p
            v-if="group.status === 'CLOSED'"
            class="muted"
          >
            Este grupo encerrou as atividades.
          </p>
          <p
            v-if="group.description"
            class="about"
          >
            {{ group.description }}
          </p>
          <p
            v-if="group.people.length"
            class="muted"
          >
            Equipe: {{ group.people.map(p => p.role === 'LEADER' ? `${p.displayName} (líder)` : p.displayName).join(', ') }}
          </p>
          <div class="actions">
            <UiButton
              size="sm"
              :variant="group.following ? 'secondary' : 'primary'"
              :icon="group.following ? BellOff : Bell"
              :loading="busy"
              @click="toggleFollow"
            >
              {{ group.following ? 'Deixar de seguir' : 'Seguir' }}
            </UiButton>
            <UiButton
              size="sm"
              :icon="Share2"
              @click="share(group.name)"
            >
              Compartilhar
            </UiButton>
            <UiButton
              v-if="signedIn"
              size="sm"
              variant="ghost"
              :icon="Flag"
              @click="reporting = true"
            >
              Denunciar
            </UiButton>
          </div>
        </div>
      </header>

      <section
        v-if="group.links.length || group.donationUrl"
        class="card outside"
        aria-labelledby="h-links"
      >
        <h2 id="h-links">
          Links do grupo
        </h2>
        <ul>
          <li v-if="group.donationUrl">
            <a
              :href="group.donationUrl"
              target="_blank"
              rel="noopener noreferrer nofollow ugc"
            >Apoiar o grupo<span class="sr-only"> (abre outro site)</span> <ExternalLink
              :size="14"
              aria-hidden="true"
            /></a>
          </li>
          <li
            v-for="l in group.links"
            :key="l.url"
          >
            <a
              :href="l.url"
              target="_blank"
              rel="noopener noreferrer nofollow ugc"
            >{{ l.label }}<span class="sr-only"> (abre outro site)</span> <ExternalLink
              :size="14"
              aria-hidden="true"
            /></a>
          </li>
        </ul>
        <p class="muted">
          {{ group.donationUrl ? 'A doação é feita fora do Mangytoons e vai direto para o grupo. ' : '' }}Não nos responsabilizamos por sites e links externos.
        </p>
      </section>

      <section
        v-if="works.data.value?.nodes.length"
        aria-labelledby="h-obras"
      >
        <div class="title">
          <h2 id="h-obras">
            Obras
          </h2>
          <NuxtLink :to="{ path: '/catalogo', query: { grupo: group.id } }">
            Ver no catálogo
          </NuxtLink>
        </div>
        <WorkGrid :works="works.data.value.nodes.slice(0, 12)" />
      </section>

      <section aria-labelledby="h-lancamentos">
        <h2 id="h-lancamentos">
          Lançamentos
        </h2>
        <StateBlock
          :pending="chapters.pending.value && !chapters.items.value.length"
          :error="chapters.items.value.length ? null : chapters.error.value"
          @retry="chapters.refresh"
        >
          <ul
            v-if="chapters.items.value.length"
            class="releases"
          >
            <li
              v-for="c in chapters.items.value"
              :key="c.id"
            >
              <NuxtLink :to="`/ler/${c.id}`">
                {{ c.work?.title }} · {{ chapterLabel(c) }}
              </NuxtLink>
              <span class="muted">{{ relativeTime(c.publishedAt) }}</span>
            </li>
          </ul>
          <p
            v-else
            class="muted"
          >
            Nenhum capítulo no ar ainda.
          </p>
          <UiButton
            v-if="chapters.hasMore.value"
            :loading="chapters.loadingMore.value"
            @click="chapters.loadMore"
          >
            Carregar mais
          </UiButton>
        </StateBlock>
      </section>
      <GroupReportDialog
        :id="group.id"
        v-model:open="reporting"
      />
    </div>
  </StateBlock>
</template>

<style scoped>
.page {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-8);
}

.head {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-4) var(--space-6);
}

.who {
  display: grid;
  flex: 1 1 16rem;
  gap: var(--space-2);
  min-width: 0;
  overflow-wrap: anywhere;
}

h1,
h2,
p {
  margin: 0;
}

.about {
  max-width: 42rem;
  white-space: pre-line;
}

.actions,
.outside ul {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2) var(--space-4);
}

.outside,
section {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-3);
}

ul {
  margin: 0;
  padding: 0;
  list-style: none;
}

.outside a {
  overflow-wrap: anywhere;
}

.outside p {
  font-size: var(--text-sm);
}

.title {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
  align-items: baseline;
  justify-content: space-between;
}

.releases li {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1) var(--space-4);
  justify-content: space-between;
  padding: var(--space-3) 0;
  border-bottom: 1px solid var(--border);
  overflow-wrap: anywhere;
}
</style>
