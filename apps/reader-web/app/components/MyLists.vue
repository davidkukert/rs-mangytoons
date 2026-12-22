<script setup lang="ts">
import { ListPlus, Plus } from 'lucide-vue-next'
import { MY_LIKED_LISTS, MY_LISTS } from '~/graphql/operations'
import type { Connection, PublicListCard, ReadingListCard, ReadingListTexts } from '~/graphql/types'

/** The reader's own lists, the ones of others they edit and the ones they liked, in the library. */
const api = useApi()
const creating = ref(false)
const { data, error, pending, refresh } = useAsync(() => api.request<{ myLists: ReadingListCard[], mySharedLists: ReadingListCard[] }>(MY_LISTS))
const lists = computed(() => data.value?.myLists ?? [])
const shared = computed(() => data.value?.mySharedLists ?? [])
const liked = useMore<PublicListCard>(async after =>
  (await api.request<{ myLikedLists: Connection<PublicListCard> }>(MY_LIKED_LISTS, { after })).myLikedLists)
const created = (l: ReadingListTexts) => navigateTo(`/listas/${l.id}`)
</script>

<template>
  <div>
    <StateBlock
      :pending="pending && !data"
      :error="error"
      @retry="refresh"
    >
      <UiEmptyState
        v-if="!lists.length"
        :icon="ListPlus"
        title="Nenhuma lista ainda"
        description="Junte obras do jeito que quiser, como &quot;Para ler nas férias&quot;. Só você vê uma lista, a não ser que a torne pública."
      >
        <UiButton
          variant="primary"
          :icon="Plus"
          @click="creating = true"
        >
          Criar lista
        </UiButton>
      </UiEmptyState>
      <template v-else>
        <div class="bar">
          <p>{{ lists.length }} de 50 listas</p>
          <UiButton
            size="sm"
            :icon="Plus"
            @click="creating = true"
          >
            Nova lista
          </UiButton>
        </div>
        <ul
          class="lists"
          aria-label="Suas listas"
        >
          <li
            v-for="l in lists"
            :key="l.id"
          >
            <ListCard
              :to="`/listas/${l.id}`"
              :title="l.title"
              :covers="l.previews"
              :meta="`${workCountLabel(l.workCount)} · ${LIST_STATE_LABEL[l.state ?? 'PRIVATE']}`"
            />
          </li>
        </ul>
      </template>
    </StateBlock>
    <section
      v-if="shared.length"
      class="liked"
      aria-labelledby="h-grupo"
    >
      <h2 id="h-grupo">
        Listas em grupo
      </h2>
      <ul class="lists">
        <li
          v-for="l in shared"
          :key="l.id"
        >
          <ListCard
            :to="`/listas/${l.id}`"
            :title="l.title"
            :covers="l.previews"
            :meta="[l.owner && `De ${l.owner}`, workCountLabel(l.workCount)].filter(Boolean).join(' · ')"
          />
        </li>
      </ul>
    </section>
    <section
      v-if="liked.items.value.length"
      class="liked"
      aria-labelledby="h-curtidas"
    >
      <h2 id="h-curtidas">
        Listas que você curtiu
      </h2>
      <ul class="lists">
        <li
          v-for="l in liked.items.value"
          :key="l.id"
        >
          <ListCard
            :to="`/listas/${l.id}`"
            :title="l.title"
            :covers="l.previews"
            :meta="publicListMeta(l)"
          />
        </li>
      </ul>
      <UiButton
        v-if="liked.hasMore.value"
        class="more"
        :loading="liked.loadingMore.value"
        @click="liked.loadMore"
      >
        Carregar mais
      </UiButton>
    </section>
    <ListFormDialog
      v-model:open="creating"
      @saved="created"
    />
  </div>
</template>

<style scoped>
.bar {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
  align-items: center;
  justify-content: space-between;
  margin-bottom: var(--space-4);
}

.bar p {
  margin: 0;
  color: var(--muted);
}

.lists {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 16rem), 1fr));
  gap: var(--space-4);
  margin: 0;
  padding: 0;
  list-style: none;
}

.liked {
  margin-top: var(--space-8);
}

h2 {
  margin: 0 0 var(--space-4);
  font-size: var(--text-xl);
}

.more {
  margin-top: var(--space-4);
}
</style>
