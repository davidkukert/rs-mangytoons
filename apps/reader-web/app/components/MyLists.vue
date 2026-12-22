<script setup lang="ts">
import { ListPlus, Plus } from 'lucide-vue-next'
import { MY_LISTS } from '~/graphql/operations'
import type { ReadingListCard, ReadingListTexts } from '~/graphql/types'

/** The reader's own lists, in the library. */
const api = useApi()
const creating = ref(false)
const { data, error, pending, refresh } = useAsync(() => api.request<{ myLists: ReadingListCard[] }>(MY_LISTS))
const lists = computed(() => data.value?.myLists ?? [])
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
            <NuxtLink :to="`/listas/${l.id}`">
              <span
                class="covers"
                aria-hidden="true"
              >
                <WorkCover
                  v-for="w in l.previews"
                  :key="w.id"
                  :cover="w.cover"
                  :title="w.title"
                  sizes="4rem"
                  decorative
                />
                <ListPlus
                  v-if="!l.previews.length"
                  :size="24"
                />
              </span>
              <strong>{{ l.title }}</strong>
              <span class="meta">{{ workCountLabel(l.workCount) }} · {{ LIST_STATE_LABEL[l.state ?? 'PRIVATE'] }}</span>
            </NuxtLink>
          </li>
        </ul>
      </template>
    </StateBlock>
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

.lists a {
  display: grid;
  gap: var(--space-1);
  height: 100%;
  padding: var(--space-3);
  align-content: start;
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface);
  color: inherit;
  text-decoration: none;
}

.lists a:hover {
  border-color: var(--accent);
}

.covers {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: var(--space-2);
  min-height: 5rem;
  margin-bottom: var(--space-2);
  color: var(--muted);
}

.covers > svg {
  grid-column: 1 / -1;
  place-self: center;
}

.lists strong {
  overflow-wrap: anywhere;
}

.meta {
  color: var(--muted);
  font-size: var(--text-sm);
}
</style>
