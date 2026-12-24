<script setup lang="ts">
import { UsersRound } from 'lucide-vue-next'
import { GROUPS } from '~/graphql/operations'
import type { Connection, GroupCard } from '~/graphql/types'

useHead({ title: 'Grupos de tradução — Mangytoons' })
const api = useApi()
const { signedIn } = useSession()
const { parts } = useSiteParts()
const search = ref('')
const term = ref('')
let debounce: ReturnType<typeof setTimeout> | undefined
watch(search, (v) => {
  clearTimeout(debounce)
  debounce = setTimeout(() => term.value = v.trim(), 300)
})
const followed = ref(false)
const list = useMore<GroupCard>(async after =>
  (await api.request<{ groups: Connection<GroupCard> }>(GROUPS, { q: term.value, f: followed.value, after })).groups, [term, followed])
</script>

<template>
  <div>
    <h1>Grupos de tradução</h1>
    <p class="muted intro">
      Quem traduz os capítulos. Siga um grupo para saber de tudo que ele lança.
    </p>
    <div class="tools">
      <div class="field">
        <label
          class="label"
          for="busca-grupo"
        >Buscar grupo</label>
        <input
          id="busca-grupo"
          v-model="search"
          class="input"
          type="search"
          maxlength="80"
        >
      </div>
      <UiChip
        v-if="signedIn"
        :pressed="followed"
        @click="followed = !followed"
      >
        Só os que sigo
      </UiChip>
    </div>
    <StateBlock
      :pending="list.pending.value && !list.items.value.length"
      :error="list.items.value.length ? null : list.error.value"
      @retry="list.refresh"
    >
      <ul
        v-if="list.items.value.length"
        class="groups"
        aria-label="Grupos"
      >
        <li
          v-for="g in list.items.value"
          :key="g.id"
          class="card"
        >
          <GroupLogo
            :name="g.name"
            :logo="g.logo"
          />
          <div>
            <NuxtLink :to="`/grupos/${g.slug}`">
              {{ g.name }}
            </NuxtLink>
            <p class="muted">
              {{ groupTotals(g) }}
            </p>
          </div>
        </li>
      </ul>
      <UiEmptyState
        v-else
        :icon="UsersRound"
        :title="followed && !term ? 'Você ainda não segue nenhum grupo' : 'Nenhum grupo encontrado'"
        :description="followed && !term ? 'Abra a página de um grupo para seguir.' : 'Confira o nome ou limpe a busca.'"
      />
      <UiButton
        v-if="list.hasMore.value"
        class="more"
        :loading="list.loadingMore.value"
        @click="list.loadMore"
      >
        Carregar mais
      </UiButton>
    </StateBlock>
    <p
      v-if="parts.groupRequests"
      class="ask"
    >
      Seu grupo traduz mangás? <NuxtLink to="/grupos/pedir">
        Peça o cadastro
      </NuxtLink>.
    </p>
  </div>
</template>

<style scoped>
.intro {
  margin-top: 0;
}

.tools {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
  align-items: flex-end;
  margin-bottom: var(--space-5);
}

.field {
  flex: 0 1 22rem;
  margin: 0;
}

.groups {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 17rem), 1fr));
  gap: var(--space-3);
  margin: 0;
  padding: 0;
  list-style: none;
}

.card {
  display: flex;
  gap: var(--space-3);
  align-items: center;
  overflow-wrap: anywhere;
}

.card p {
  margin: 0;
  font-size: var(--text-sm);
}

.more,
.ask {
  margin-top: var(--space-5);
}
</style>
