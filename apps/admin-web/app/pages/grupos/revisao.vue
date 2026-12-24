<script setup lang="ts">
import { ANSWER_WORK_SUGGESTION, CHAPTERS_TO_REVIEW, WORK_SUGGESTIONS } from '~/graphql/operations'
import type { Connection } from '~/graphql/types'
import type { WorkSuggestion } from '~/utils/groups'
import type { ShowcaseWork } from '~/utils/showcase'

useHead({ title: 'Revisão — Mangytoons Admin' })
useTrail(() => [{ label: 'Revisão' }])
const api = useApi()
const { refresh } = usePendingCounts()

interface Sent {
  publishAt: string | null
  submittedAt: string
  submittedBy: string | null
  group: { id: string, name: string } | null
  chapter: { id: string, displayNumber: string, title: string, pageCount: number, work: { id: string, title: string } | null }
}
const sent = usePagedList<Sent>(async after => (await api.request<{ chaptersToReview: Connection<Sent> }>(CHAPTERS_TO_REVIEW, { after })).chaptersToReview)
const COLUMNS: UiColumn[] = [
  { key: 'chapter', label: 'Capítulo' },
  { key: 'group', label: 'Grupo' },
  { key: 'pages', label: 'Páginas', align: 'end' },
  { key: 'submittedAt', label: 'Enviado' },
  { key: 'publishAt', label: 'Publicar em' },
]

const suggestions = useAsync(async () => (await api.request<{ workSuggestions: WorkSuggestion[] }>(WORK_SUGGESTIONS)).workSuggestions)
async function answered() {
  await suggestions.refresh()
  void refresh()
}
const refusing = ref<WorkSuggestion | null>(null)
const refuseOpen = computed({
  get: () => !!refusing.value,
  set: (v: boolean) => {
    if (!v) refusing.value = null
  },
})
async function refuse(answer: string) {
  await api.request(ANSWER_WORK_SUGGESTION, { id: refusing.value!.id, w: null, a: answer })
  useToast().ok('Sugestão respondida.')
  await answered()
}
const accepting = ref<WorkSuggestion | null>(null)
const acceptOpen = computed({
  get: () => !!accepting.value,
  set: (v: boolean) => {
    if (!v) accepting.value = null
  },
})
const picked = ref<ShowcaseWork[]>([])
const busy = ref(false)
function startAccepting(s: WorkSuggestion) {
  picked.value = []
  accepting.value = s
}
async function accept() {
  busy.value = true
  const ok = await withFeedback(() => api.request(ANSWER_WORK_SUGGESTION, { id: accepting.value!.id, w: picked.value[0]!.id, a: '' }), 'Obra liberada para o grupo.')
  busy.value = false
  if (!ok) return
  accepting.value = null
  await answered()
}
</script>

<template>
  <div class="review">
    <h1>Revisão</h1>
    <section aria-labelledby="h-capitulos">
      <h2 id="h-capitulos">
        Capítulos enviados
      </h2>
      <StateBlock
        :error="sent.error.value && !sent.rows.value.length ? sent.error.value : null"
        @retry="sent.refresh"
      >
        <UiDataTable
          :columns="COLUMNS"
          :rows="sent.rows.value"
          :row-key="r => r.chapter.id"
          :loading="sent.pending.value"
          :density-toggle="false"
          label="Capítulos enviados"
          empty-title="Nada para revisar."
          empty-description="O que os grupos enviarem aparece aqui, do mais antigo para o mais novo."
        >
          <template #cell-chapter="{ row }">
            <NuxtLink :to="`/obras/${row.chapter.work?.id}/capitulos/${row.chapter.id}`">
              {{ row.chapter.work?.title }} · {{ chapterLabel(row.chapter) }}
            </NuxtLink>
          </template>
          <template #cell-group="{ row }">
            <NuxtLink
              v-if="row.group"
              :to="`/grupos/${row.group.id}`"
            >
              {{ row.group.name }}
            </NuxtLink>
          </template>
          <template #cell-pages="{ row }">
            {{ row.chapter.pageCount }}
          </template>
          <template #cell-submittedAt="{ row }">
            {{ relativeTime(row.submittedAt) }}{{ row.submittedBy ? `, por ${row.submittedBy}` : '' }}
          </template>
          <template #cell-publishAt="{ row }">
            {{ row.publishAt ? formatDateTime(row.publishAt) : 'Ao aprovar' }}
          </template>
        </UiDataTable>
        <UiButton
          v-if="sent.hasMore.value"
          :loading="sent.loadingMore.value"
          @click="sent.loadMore"
        >
          Carregar mais
        </UiButton>
      </StateBlock>
    </section>

    <section aria-labelledby="h-sugestoes">
      <h2 id="h-sugestoes">
        Obras sugeridas
      </h2>
      <StateBlock
        :pending="suggestions.pending.value && !suggestions.data.value"
        :error="suggestions.data.value ? null : suggestions.error.value"
        :empty="!suggestions.data.value?.length"
        empty-text="Nenhuma sugestão esperando resposta."
        @retry="suggestions.refresh"
      >
        <ul>
          <li
            v-for="s in suggestions.data.value"
            :key="s.id"
            class="card"
          >
            <h3>{{ s.title }}</h3>
            <p class="muted">
              {{ s.group?.name }} · {{ relativeTime(s.createdAt) }}
            </p>
            <p v-if="s.note">
              {{ s.note }}
            </p>
            <p v-if="s.link">
              <a
                :href="s.link"
                target="_blank"
                rel="noopener noreferrer nofollow"
              >{{ s.link }}</a>
            </p>
            <div class="row">
              <UiButton
                variant="primary"
                size="sm"
                @click="startAccepting(s)"
              >
                Aceitar<span class="sr-only"> {{ s.title }}</span>
              </UiButton>
              <UiButton
                size="sm"
                @click="refusing = s"
              >
                Recusar<span class="sr-only"> {{ s.title }}</span>
              </UiButton>
            </div>
          </li>
        </ul>
      </StateBlock>
    </section>

    <GroupRequests />
    <GroupReports />

    <ReasonDialog
      v-model:open="refuseOpen"
      title="Recusar a sugestão"
      label="Motivo"
      hint="O grupo recebe este texto."
      confirm-label="Recusar"
      :action="refuse"
    />
    <UiDialog
      v-model:open="acceptOpen"
      title="Aceitar a sugestão"
      description="Escolha a obra no catálogo. O grupo passa a trabalhar nela."
      size="md"
    >
      <WorkPicker
        v-model="picked"
        label="Obra escolhida"
        :max="1"
      />
      <p>
        Ainda não existe? <NuxtLink to="/obras/nova">
          Cadastre a obra
        </NuxtLink> e volte aqui.
      </p>
      <template #footer>
        <UiButton
          variant="ghost"
          @click="accepting = null"
        >
          Cancelar
        </UiButton>
        <UiButton
          variant="primary"
          :loading="busy"
          :disabled="!picked.length"
          @click="accept"
        >
          Aceitar e liberar
        </UiButton>
      </template>
    </UiDialog>
  </div>
</template>

<style scoped>
.review {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-5);
}

h1,
h2,
h3,
p {
  margin: 0;
}

section,
ul,
li {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-3);
}

ul {
  margin: 0;
  padding: 0;
  list-style: none;
}

li {
  gap: var(--space-2);
  overflow-wrap: anywhere;
}
</style>
