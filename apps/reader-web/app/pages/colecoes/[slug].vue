<script setup lang="ts">
import { COLLECTION } from '~/graphql/operations'
import type { CollectionDetail } from '~/graphql/types'

const route = useRoute()
const api = useApi()
const { data, error, pending, refresh } = useAsync(() =>
  api.request<{ collection: CollectionDetail | null }>(COLLECTION, { slug: String(route.params.slug) }))
const collection = computed(() => data.value?.collection ?? null)
useHead({ title: () => `${collection.value?.title ?? 'Coleção'} — Mangytoons` })
</script>

<template>
  <StateBlock
    :pending="pending && !data"
    :error="error"
    :empty="!pending && !collection"
    @retry="refresh"
  >
    <template #empty>
      <UiEmptyState
        title="Coleção não encontrada"
        description="Ela pode ter sido removida ou ainda não foi publicada."
      >
        <UiButton to="/catalogo">
          Ir para o catálogo
        </UiButton>
      </UiEmptyState>
      <h1 class="sr-only">
        Coleção não encontrada
      </h1>
    </template>
    <div v-if="collection">
      <header class="head">
        <p class="eyebrow">
          <NuxtLink to="/colecoes">
            Coleções
          </NuxtLink>
        </p>
        <h1>{{ collection.title }}</h1>
        <p
          v-if="collection.description"
          class="description"
        >
          {{ collection.description }}
        </p>
        <p class="hint">
          {{ workCountLabel(collection.workCount) }}{{ collection.credit ? ` · a partir de uma lista de ${collection.credit}` : '' }}
        </p>
      </header>
      <WorkGrid
        :works="collection.works"
        :eager="6"
      />
    </div>
  </StateBlock>
</template>

<style scoped>
.head {
  margin-bottom: var(--space-6);
}

.head h1 {
  margin: var(--space-1) 0 var(--space-2);
}

.description {
  max-width: 42rem;
  margin: 0 0 var(--space-2);
}

.head .hint {
  margin: 0;
}
</style>
