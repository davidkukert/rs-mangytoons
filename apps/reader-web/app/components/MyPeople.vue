<script setup lang="ts">
import { MY_BLOCKS, MY_FOLLOWING, SET_FOLLOWING, UNBLOCK } from '~/graphql/operations'
import type { Connection } from '~/graphql/types'

/** Who the reader follows and who they blocked. */
const api = useApi()
const toast = useUiToast()
interface Person { id: string, name: string }
const following = useMore<Person>(async after => (await api.request<{ myFollowing: Connection<Person> }>(MY_FOLLOWING, { after })).myFollowing)
const blocks = useAsync(async () => (await api.request<{ myBlocks: { id: string, name: string | null }[] }>(MY_BLOCKS)).myBlocks)

const box = ref<HTMLElement | null>(null)
const busy = ref<string | null>(null)
async function leave(id: string, title: string, send: () => Promise<unknown>, refresh: () => Promise<unknown>) {
  if (busy.value) return
  busy.value = id
  try {
    await send()
    toast.push({ title, tone: 'ok' })
    await refresh()
    // the button that had the focus is gone
    await nextTick()
    box.value?.focus()
  }
  catch (e) {
    toast.push({ title: 'Não foi possível salvar', description: errorMessage(e), tone: 'danger' })
  }
  finally {
    busy.value = null
  }
}
const unfollow = (p: Person) => leave(p.id, `Você deixou de seguir ${p.name}`, () => api.request(SET_FOLLOWING, { p: p.id, f: false }), following.refresh)
const unblock = (b: { id: string, name: string | null }) => leave(b.id, 'Pessoa desbloqueada', () => api.request(UNBLOCK, { id: b.id }), blocks.refresh)
</script>

<template>
  <div
    ref="box"
    class="people"
    tabindex="-1"
  >
    <h3>Quem você segue</h3>
    <StateBlock
      :pending="following.pending.value && !following.items.value.length"
      :error="following.items.value.length ? null : following.error.value"
      @retry="following.refresh"
    >
      <ul
        v-if="following.items.value.length"
        aria-label="Quem você segue"
      >
        <li
          v-for="p in following.items.value"
          :key="p.id"
        >
          <NuxtLink :to="`/pessoas/${p.id}`">
            {{ p.name }}
          </NuxtLink>
          <UiButton
            size="sm"
            :loading="busy === p.id"
            :aria-label="`Deixar de seguir ${p.name}`"
            @click="unfollow(p)"
          >
            Deixar de seguir
          </UiButton>
        </li>
      </ul>
      <p
        v-else
        class="muted"
      >
        Ninguém por enquanto. O perfil de quem faz uma lista pública abre pelo nome da pessoa.
      </p>
      <UiButton
        v-if="following.hasMore.value"
        size="sm"
        :loading="following.loadingMore.value"
        @click="following.loadMore"
      >
        Carregar mais
      </UiButton>
    </StateBlock>
    <template v-if="blocks.data.value?.length">
      <h3>Quem você bloqueou</h3>
      <ul aria-label="Quem você bloqueou">
        <li
          v-for="b in blocks.data.value"
          :key="b.id"
        >
          <span>{{ b.name ?? 'Conta removida' }}</span>
          <UiButton
            size="sm"
            :loading="busy === b.id"
            :aria-label="`Desbloquear ${b.name ?? 'conta removida'}`"
            @click="unblock(b)"
          >
            Desbloquear
          </UiButton>
        </li>
      </ul>
    </template>
  </div>
</template>

<style scoped>
.people {
  display: grid;
  gap: var(--space-3);
}

h3,
p {
  margin: 0;
}

h3 {
  font-size: var(--text-base);
}

ul {
  margin: 0;
  padding: 0;
  list-style: none;
}

li {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  padding: var(--space-2) 0;
  overflow-wrap: anywhere;
}

.muted {
  color: var(--muted);
  font-size: var(--text-sm);
}
</style>
