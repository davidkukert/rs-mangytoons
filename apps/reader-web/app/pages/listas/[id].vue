<script setup lang="ts">
import { ArrowUpDown, Ban, Flag, Globe, Heart, Lock, Pencil, Share2, Trash2, Users, X } from 'lucide-vue-next'
import { DELETE_LIST, READING_LIST, REORDER_LIST, SET_LIST_LIKED, SET_LIST_PUBLIC, SET_WORK_IN_LIST } from '~/graphql/operations'
import type { Connection, ListMember, ReadingListState, ReadingListTexts, WorkCard } from '~/graphql/types'

const api = useApi()
const route = useRoute()
const { signedIn } = useSession()
const share = useShare()
const toast = useUiToast()
const id = computed(() => String(route.params.id))

interface Detail extends ReadingListTexts { mine: boolean, canEdit: boolean, members: ListMember[] | null, inviteExpiresAt: string | null, commentsEnabled: boolean, owner: string | null, ownerProfileId: string | null, reported: boolean, liked: boolean, likeCount: number, works: Connection<WorkCard> }
const publicListsEnabled = ref(true)
const works = ref<WorkCard[]>([])
// at most 200 works, 50 at a time (query complexity)
const { data, error, pending, refresh } = useAsync(async () => {
  let list: Detail | null = null
  const all: WorkCard[] = []
  let after: string | null = null
  do {
    const d: { readingList: Detail | null, publicListsEnabled: boolean } = await api.request(READING_LIST, { id: id.value, after })
    publicListsEnabled.value = d.publicListsEnabled
    const page: Detail | null = d.readingList
    if (!page) return null
    list ??= page
    all.push(...page.works.nodes)
    after = page.works.pageInfo.hasNextPage ? page.works.pageInfo.endCursor : null
  } while (after)
  works.value = all
  return list
}, { watch: [id, signedIn] })
const list = computed(() => data.value ?? null)
useHead({ title: () => `${list.value?.title ?? 'Lista'} — Mangytoons` })

const editing = ref(false)
function saved(l: ReadingListTexts) {
  if (data.value) Object.assign(data.value, { title: l.title, description: l.description, state: l.state })
  toast.push({ title: l.state === 'IN_REVIEW' ? 'Lista salva e em análise' : 'Lista salva', tone: 'ok' })
}

// ----- who sees it -----------------------------------------------------------------------
const state = computed<ReadingListState>(() => list.value?.state ?? 'PUBLIC')
const isPublic = computed(() => state.value === 'PUBLIC' || state.value === 'IN_REVIEW')
const publishing = ref(false)
async function togglePublic() {
  if (publishing.value) return
  publishing.value = true
  failed.value = ''
  try {
    const d = await api.request<{ setListPublic: { state: ReadingListState } }>(SET_LIST_PUBLIC, { id: id.value, p: !isPublic.value })
    if (data.value) data.value.state = d.setListPublic.state
    const done = { PUBLIC: 'Lista publicada', IN_REVIEW: 'Lista enviada para análise', PRIVATE: 'A lista agora é privada', REFUSED: '', HIDDEN: '' }
    toast.push({ title: done[d.setListPublic.state], tone: 'ok' })
  }
  catch (e) {
    failed.value = (e as { code?: string }).code === 'FORBIDDEN' ? 'Você está sem publicar por decisão da moderação.' : errorMessage(e)
  }
  finally {
    publishing.value = false
  }
}
const liking = ref(false)
async function toggleLike() {
  const l = data.value
  if (!l || liking.value) return
  if (!signedIn.value) return void navigateTo({ path: '/entrar', query: { next: route.fullPath } })
  liking.value = true
  try {
    const d = await api.request<{ setListLiked: { liked: boolean, likeCount: number } }>(SET_LIST_LIKED, { id: id.value, l: !l.liked })
    Object.assign(l, d.setListLiked)
  }
  catch (e) {
    toast.push({ title: 'Não foi possível curtir a lista', description: errorMessage(e), tone: 'danger' })
  }
  finally {
    liking.value = false
  }
}
const blocking = ref(false)
const reporting = ref(false)
function reported() {
  if (data.value) data.value.reported = true
  toast.push({ title: 'Lista denunciada', description: 'A moderação vai avaliar. Obrigado!', tone: 'ok' })
}

// ----- organizing: every change is saved at once, one request at a time --------------
const organizing = ref(false)
async function toggleOrganizing() {
  organizing.value = !organizing.value
  // others may have changed it in the meantime
  if (list.value?.members?.length || !list.value?.mine) await refresh()
}
const people = ref(false)
async function left() {
  toast.push({ title: 'Você saiu da lista', tone: 'ok' })
  if (state.value === 'PUBLIC') await refresh()
  else await navigateTo({ path: '/biblioteca', query: { aba: 'listas' } }, { replace: true })
}
const failed = ref('')
let sending = false
let waiting = false
async function saveOrder(order: WorkCard[]) {
  works.value = order
  waiting = true
  if (sending) return
  sending = true
  failed.value = ''
  try {
    while (waiting) {
      waiting = false
      await api.request(REORDER_LIST, { id: id.value, w: works.value.map(w => w.id) })
    }
  }
  catch (e) {
    waiting = false
    failed.value = `A ordem não foi salva: ${errorMessage(e)}`
    await refresh()
  }
  finally {
    sending = false
  }
}
const removing = ref<string | null>(null)
async function put(work: WorkCard, present: boolean) {
  await api.request(SET_WORK_IN_LIST, { l: id.value, w: work.id, p: present })
}
async function remove(work: WorkCard) {
  if (removing.value) return
  removing.value = work.id
  failed.value = ''
  try {
    await put(work, false)
    works.value = works.value.filter(w => w.id !== work.id)
    if (!works.value.length) organizing.value = false
    toast.push({ title: 'Obra removida da lista', description: work.title, tone: 'ok' })
    // the button that had the focus is gone
    nextTick(() => document.getElementById('organizar')?.focus())
  }
  catch (e) {
    failed.value = errorMessage(e)
  }
  finally {
    removing.value = null
  }
}

const confirmDelete = ref(false)
const deleting = ref(false)
async function destroy() {
  deleting.value = true
  try {
    await api.request(DELETE_LIST, { id: id.value })
    toast.push({ title: 'Lista excluída', tone: 'ok' })
    await navigateTo({ path: '/biblioteca', query: { aba: 'listas' } }, { replace: true })
  }
  catch (e) {
    toast.push({ title: 'Não foi possível excluir a lista', description: errorMessage(e), tone: 'danger' })
  }
  finally {
    deleting.value = false
  }
}
</script>

<template>
  <StateBlock
    :pending="pending && !data"
    :error="error"
    :empty="!pending && !list"
    @retry="refresh"
  >
    <template #empty>
      <h1 class="sr-only">
        Lista não encontrada
      </h1>
      <UiEmptyState
        title="Lista não encontrada"
        :description="signedIn ? 'Ela pode ter sido excluída ou não estar pública.' : 'Ela pode ter sido excluída ou não estar pública. Se for sua, entre na conta.'"
      >
        <UiButton
          v-if="signedIn"
          :to="{ path: '/biblioteca', query: { aba: 'listas' } }"
        >
          Ver minhas listas
        </UiButton>
        <UiButton
          v-else
          :to="{ path: '/entrar', query: { next: route.fullPath } }"
        >
          Entrar
        </UiButton>
      </UiEmptyState>
    </template>
    <div v-if="list">
      <header class="head">
        <p class="eyebrow">
          Lista
        </p>
        <h1>{{ list.title }}</h1>
        <p
          v-if="list.description"
          class="description"
        >
          {{ list.description }}
        </p>
        <p class="hint">
          <component
            :is="state === 'PUBLIC' ? Globe : Lock"
            :size="14"
            aria-hidden="true"
          />
          <span>
            <template v-if="list.mine">{{ LIST_STATE_LABEL[state] }}</template>
            <template v-else>De <NuxtLink
              v-if="list.ownerProfileId"
              :to="`/pessoas/${list.ownerProfileId}`"
            >{{ list.owner }}</NuxtLink><template v-else>{{ list.owner }}</template></template>
            · {{ workCountLabel(works.length) }}{{ list.mine && list.likeCount ? ` · ${likeCountLabel(list.likeCount)}` : '' }}
          </span>
        </p>
        <p
          v-if="list.mine && (LIST_STATE_HELP[state] || !publicListsEnabled)"
          class="notice"
        >
          {{ LIST_STATE_HELP[state] ?? 'As listas públicas estão desligadas no site por enquanto: só você vê esta lista.' }}
        </p>
        <div class="actions">
          <button
            v-if="!list.mine && state === 'PUBLIC'"
            class="btn btn-sm like"
            type="button"
            :aria-pressed="list.liked"
            @click="toggleLike"
          >
            <Heart
              :size="16"
              :fill="list.liked ? 'currentColor' : 'none'"
              aria-hidden="true"
            />
            Curtir<span v-if="list.likeCount"> · {{ list.likeCount }}<span class="sr-only"> {{ list.likeCount === 1 ? 'curtida' : 'curtidas' }}</span></span>
          </button>
          <UiButton
            v-if="state === 'PUBLIC' && publicListsEnabled"
            size="sm"
            :icon="Share2"
            @click="share(list.title)"
          >
            Compartilhar
          </UiButton>
          <UiButton
            v-if="list.mine && state !== 'HIDDEN' && (publicListsEnabled || isPublic)"
            size="sm"
            :icon="isPublic ? Lock : Globe"
            :loading="publishing"
            @click="togglePublic"
          >
            {{ isPublic ? 'Tornar privada' : 'Tornar pública' }}
          </UiButton>
          <UiButton
            v-if="list.canEdit"
            size="sm"
            :icon="Users"
            @click="people = true"
          >
            Participantes<span v-if="list.members?.length"> · {{ list.members.length + 1 }}</span>
          </UiButton>
          <UiButton
            v-if="list.canEdit && works.length"
            id="organizar"
            size="sm"
            :icon="ArrowUpDown"
            :aria-pressed="organizing"
            @click="toggleOrganizing"
          >
            {{ organizing ? 'Concluir' : 'Organizar' }}
          </UiButton>
          <template v-if="!list.mine">
            <span
              v-if="list.reported"
              class="hint"
            >Denunciada</span>
            <UiButton
              v-else-if="state === 'PUBLIC'"
              size="sm"
              variant="ghost"
              :icon="Flag"
              :to="signedIn ? undefined : { path: '/entrar', query: { next: route.fullPath } }"
              @click="reporting = signedIn"
            >
              Denunciar
            </UiButton>
            <UiButton
              v-if="signedIn"
              size="sm"
              variant="ghost"
              :icon="Ban"
              @click="blocking = true"
            >
              Bloquear quem criou
            </UiButton>
          </template>
          <template v-else>
            <UiButton
              size="sm"
              :icon="Pencil"
              @click="editing = true"
            >
              Editar
            </UiButton>
            <UiButton
              size="sm"
              variant="ghost"
              :icon="Trash2"
              @click="confirmDelete = true"
            >
              Excluir
            </UiButton>
          </template>
        </div>
        <p
          v-if="failed"
          class="field-error"
          role="alert"
        >
          {{ failed }}
        </p>
      </header>

      <UiEmptyState
        v-if="!works.length"
        title="Esta lista está vazia"
        :description="list.canEdit ? 'Na página de uma obra, use “Adicionar a uma lista”.' : 'Quem criou ainda não adicionou obras.'"
      >
        <UiButton
          to="/catalogo"
          variant="primary"
        >
          Explorar o catálogo
        </UiButton>
      </UiEmptyState>
      <UiOrderedList
        v-else-if="organizing && list.canEdit"
        :model-value="works"
        label="Obras da lista"
        @update:model-value="saveOrder"
      >
        <template #default="{ item }">
          <span class="row">
            <WorkCover
              class="thumb"
              :cover="item.cover"
              :title="item.title"
              sizes="2.5rem"
              decorative
            />
            <span class="name">{{ item.title }}</span>
          </span>
        </template>
        <template #actions="{ item }">
          <UiIconButton
            :icon="X"
            :label="`Remover ${item.title}`"
            size="sm"
            :disabled="removing === item.id"
            @click="remove(item)"
          />
        </template>
      </UiOrderedList>
      <WorkGrid
        v-else
        :works="works"
        :eager="6"
      />

      <ListComments
        v-if="state === 'PUBLIC' && publicListsEnabled"
        :id="id"
        :key="id"
        v-model:enabled="list.commentsEnabled"
        :mine="list.mine"
      />

      <ListPeopleDialog
        v-if="list.members"
        :id="id"
        v-model:open="people"
        v-model:members="list.members"
        v-model:expires="list.inviteExpiresAt"
        :title="list.title"
        :owner="list.owner"
        :mine="list.mine"
        @left="left"
      />
      <TextReportDialog
        :id="id"
        v-model:open="reporting"
        kind="list"
        @reported="reported"
      />
      <BlockDialog
        v-model:open="blocking"
        :name="list.owner ?? 'esta pessoa'"
        :person="{ listId: id }"
      />
      <ListFormDialog
        v-model:open="editing"
        :list="list"
        @saved="saved"
      />
      <UiDialog
        v-model:open="confirmDelete"
        title="Excluir a lista?"
        :description="`&quot;${list.title}&quot; será excluída para sempre. As obras continuam no catálogo e na sua biblioteca.`"
        size="sm"
      >
        <template #footer>
          <UiButton
            variant="ghost"
            @click="confirmDelete = false"
          >
            Cancelar
          </UiButton>
          <UiButton
            variant="danger"
            :loading="deleting"
            @click="destroy"
          >
            Excluir lista
          </UiButton>
        </template>
      </UiDialog>
    </div>
  </StateBlock>
</template>

<style scoped>
.head {
  margin-bottom: var(--space-6);
}

.head h1 {
  margin: var(--space-1) 0 var(--space-2);
  overflow-wrap: anywhere;
}

.description {
  max-width: 42rem;
  margin: 0 0 var(--space-2);
  overflow-wrap: anywhere;
  white-space: pre-line;
}

.head .hint {
  display: flex;
  gap: var(--space-1);
  align-items: center;
  margin: 0;
}

.notice {
  max-width: 42rem;
  margin: var(--space-3) 0 0;
  padding: var(--space-3);
  border-radius: var(--radius-md);
  background: var(--surface-2);
}

.actions {
  align-items: center;
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  margin-top: var(--space-4);
}

.like[aria-pressed='true'] svg {
  color: var(--accent);
}

.row {
  display: grid;
  grid-template-columns: 2.5rem minmax(0, 1fr);
  gap: var(--space-3);
  align-items: center;
}

.thumb {
  border-radius: var(--radius-sm);
}

.name {
  overflow-wrap: anywhere;
}
</style>
