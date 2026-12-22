<script setup lang="ts">
import { Ban, Flag, ListPlus, Share2, UserCheck, UserPlus } from 'lucide-vue-next'
import { PROFILE_LISTS, PUBLIC_PROFILE, SET_BLOCKED, SET_FOLLOWING } from '~/graphql/operations'
import type { Connection, PublicListCard, PublicProfile } from '~/graphql/types'

const api = useApi()
const route = useRoute()
const { signedIn } = useSession()
const share = useShare()
const toast = useUiToast()
const id = computed(() => String(route.params.id))
const signIn = computed(() => ({ path: '/entrar', query: { next: route.fullPath } }))

const { data, error, pending, refresh } = useAsync(async () =>
  (await api.request<{ profile: PublicProfile | null }>(PUBLIC_PROFILE, { id: id.value })).profile, { watch: [id, signedIn] })
const person = computed(() => data.value ?? null)
useHead({ title: () => `${person.value?.name ?? 'Perfil'} — Mangytoons` })

const EMPTY: Connection<PublicListCard> = { nodes: [], totalCount: 0, pageInfo: { hasNextPage: false, endCursor: null } }
const lists = useMore<PublicListCard>(async after =>
  (await api.request<{ profile: { lists: Connection<PublicListCard> } | null }>(PROFILE_LISTS, { id: id.value, after })).profile?.lists ?? EMPTY, [id, signedIn])

const busy = ref(false)
async function run(fn: () => Promise<unknown>) {
  if (busy.value) return
  busy.value = true
  try {
    await fn()
  }
  catch (e) {
    toast.push({ title: 'Não foi possível salvar', description: errorMessage(e), tone: 'danger' })
  }
  finally {
    busy.value = false
  }
}
function toggleFollow() {
  if (!signedIn.value) return void navigateTo(signIn.value)
  void run(async () => {
    const d = await api.request<{ setFollowing: { following: boolean, followerCount: number } }>(SET_FOLLOWING, { p: id.value, f: !data.value!.following })
    Object.assign(data.value!, d.setFollowing)
  })
}
const unblock = () => run(async () => {
  await api.request(SET_BLOCKED, { p: { profileId: id.value }, b: false })
  toast.push({ title: 'Pessoa desbloqueada', tone: 'ok' })
  await refresh()
})
const blocking = ref(false)
const reporting = ref(false)
function reported() {
  if (data.value) data.value.reported = true
  toast.push({ title: 'Perfil denunciado', description: 'A moderação vai avaliar. Obrigado!', tone: 'ok' })
}
const followers = computed(() => (person.value?.followerCount === 1 ? '1 seguidor' : `${person.value?.followerCount ?? 0} seguidores`))
const since = computed(() => (person.value?.since ? `lendo aqui desde ${new Date(person.value.since).toLocaleDateString('pt-BR', { month: 'long', year: 'numeric' })}` : ''))
</script>

<template>
  <StateBlock
    :pending="pending && !data"
    :error="error"
    :empty="!pending && !person"
    @retry="refresh"
  >
    <template #empty>
      <h1 class="sr-only">
        Perfil não encontrado
      </h1>
      <UiEmptyState
        title="Perfil não encontrado"
        description="A pessoa pode ter desligado a página dela."
      >
        <UiButton to="/colecoes">
          Ver listas dos leitores
        </UiButton>
      </UiEmptyState>
    </template>
    <div v-if="person">
      <header class="head">
        <UserAvatar
          :name="person.name"
          size="lg"
        />
        <div class="who">
          <h1>{{ person.name }}</h1>
          <p class="hint">
            {{ [followers, since].filter(Boolean).join(' · ') }}
          </p>
          <p
            v-if="person.bio && !person.blocked"
            class="bio"
          >
            {{ person.bio }}
          </p>
          <p
            v-if="person.mine && !person.listed"
            class="notice"
          >
            Só você vê esta página agora.
          </p>
          <p
            v-if="person.blocked"
            class="notice"
          >
            Você bloqueou esta pessoa.
          </p>
          <div class="actions">
            <UiButton
              v-if="person.mine"
              size="sm"
              :to="{ path: '/perfil', hash: '#h-publico' }"
            >
              Editar perfil
            </UiButton>
            <UiButton
              v-else-if="person.blocked"
              size="sm"
              :loading="busy"
              @click="unblock"
            >
              Desbloquear
            </UiButton>
            <UiButton
              v-else
              size="sm"
              :variant="person.following ? 'secondary' : 'primary'"
              :icon="person.following ? UserCheck : UserPlus"
              :loading="busy"
              @click="toggleFollow"
            >
              {{ person.following ? 'Deixar de seguir' : 'Seguir' }}
            </UiButton>
            <UiButton
              v-if="person.listed"
              size="sm"
              :icon="Share2"
              @click="share(person.name)"
            >
              Compartilhar
            </UiButton>
            <template v-if="!person.mine && signedIn">
              <UiButton
                v-if="!person.blocked"
                size="sm"
                variant="ghost"
                :icon="Ban"
                @click="blocking = true"
              >
                Bloquear
              </UiButton>
              <span
                v-if="person.reported"
                class="hint"
              >Denunciado</span>
              <UiButton
                v-else
                size="sm"
                variant="ghost"
                :icon="Flag"
                @click="reporting = true"
              >
                Denunciar
              </UiButton>
            </template>
          </div>
        </div>
      </header>

      <section
        v-if="person.showsLists && !person.blocked"
        aria-labelledby="h-listas"
      >
        <h2 id="h-listas">
          Listas
        </h2>
        <StateBlock
          :pending="lists.pending.value && !lists.items.value.length"
          :error="lists.items.value.length ? null : lists.error.value"
          @retry="lists.refresh"
        >
          <ul
            v-if="lists.items.value.length"
            class="lists"
            :aria-label="`Listas de ${person.name}`"
          >
            <li
              v-for="l in lists.items.value"
              :key="l.id"
            >
              <ListCard
                :to="`/listas/${l.id}`"
                :title="l.title"
                :covers="l.previews"
                :meta="[workCountLabel(l.workCount), l.likeCount ? likeCountLabel(l.likeCount) : ''].filter(Boolean).join(' · ')"
              />
            </li>
          </ul>
          <UiEmptyState
            v-else
            :icon="ListPlus"
            title="Nenhuma lista pública"
            :description="person.mine ? 'As listas que você tornar públicas aparecem aqui.' : 'Siga a pessoa para saber quando ela publicar uma.'"
          />
          <UiButton
            v-if="lists.hasMore.value"
            class="more"
            :loading="lists.loadingMore.value"
            @click="lists.loadMore"
          >
            Carregar mais
          </UiButton>
        </StateBlock>
      </section>

      <BlockDialog
        v-model:open="blocking"
        :name="person.name"
        :person="{ profileId: id }"
        @blocked="refresh"
      />
      <TextReportDialog
        :id="id"
        v-model:open="reporting"
        kind="profile"
        @reported="reported"
      />
    </div>
  </StateBlock>
</template>

<style scoped>
.head {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-4) var(--space-6);
  margin-bottom: var(--space-8);
}

.who {
  flex: 1 1 16rem;
  min-width: 0;
}

h1 {
  margin: 0 0 var(--space-1);
  overflow-wrap: anywhere;
}

.who p {
  max-width: 42rem;
  margin: 0;
}

.who .bio {
  margin-top: var(--space-3);
  overflow-wrap: anywhere;
  white-space: pre-line;
}

.who .notice {
  margin-top: var(--space-3);
  padding: var(--space-3);
  border-radius: var(--radius-md);
  background: var(--surface-2);
}

.actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-2);
  margin-top: var(--space-4);
}

h2 {
  margin: 0 0 var(--space-4);
  font-size: var(--text-xl);
}

.lists {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 16rem), 1fr));
  gap: var(--space-4);
  margin: 0;
  padding: 0;
  list-style: none;
}

.more {
  margin-top: var(--space-4);
}
</style>
