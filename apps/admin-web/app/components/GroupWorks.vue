<script setup lang="ts">
import { ASSIGN_GROUP_WORKS, GROUP_WORKS } from '~/graphql/operations'
import type { GroupWork } from '~/utils/groups'
import type { ShowcaseWork } from '~/utils/showcase'

/** Works a group translates. The team of the site chooses them (`manage`); its people open them. */
const props = defineProps<{ groupId: string, manage?: boolean }>()
const api = useApi()
const { confirm } = useConfirm()
const list = useAsync(async () => (await api.request<{ group: { assignedWorks: GroupWork[] } }>(GROUP_WORKS, { id: props.groupId })).group.assignedWorks)

const adding = ref(false)
const picked = ref<ShowcaseWork[]>([])
const busy = ref(false)
function start() {
  picked.value = []
  adding.value = true
}
async function assign(w: string[], on: boolean, done: string) {
  busy.value = true
  const ok = await withFeedback(async () => {
    list.data.value = (await api.request<{ assignGroupWorks: { assignedWorks: GroupWork[] } }>(ASSIGN_GROUP_WORKS, { id: props.groupId, w, on })).assignGroupWorks.assignedWorks
  }, done)
  busy.value = false
  return ok
}
async function add() {
  if (await assign(picked.value.map(w => w.id), true, 'Obras liberadas para o grupo.')) adding.value = false
}
async function remove(w: GroupWork) {
  if (await confirm({ title: `Tirar “${w.title}” do grupo?`, message: 'O grupo deixa de mexer nos capítulos desta obra. Eles continuam no ar, com o crédito.', confirmLabel: 'Tirar do grupo', danger: true })) await assign([w.id], false, 'Obra retirada do grupo.')
}
</script>

<template>
  <section
    class="works"
    aria-labelledby="h-obras"
  >
    <div class="row spread">
      <h2 id="h-obras">
        Obras
      </h2>
      <UiButton
        v-if="manage"
        @click="start"
      >
        Liberar obras
      </UiButton>
    </div>
    <p class="muted">
      {{ manage ? 'O grupo só cria capítulos nestas obras, e só mexe nos que são dele.' : 'Abra uma obra para criar e enviar capítulos.' }}
    </p>
    <StateBlock
      :pending="list.pending.value && !list.data.value"
      :error="list.data.value ? null : list.error.value"
      @retry="list.refresh"
    >
      <UiEmptyState
        v-if="!list.data.value?.length"
        title="Nenhuma obra liberada"
        :description="manage ? 'Escolha em quais obras o grupo trabalha.' : 'A equipe do site escolhe em quais obras o grupo trabalha.'"
        compact
      />
      <ul v-else>
        <li
          v-for="w in list.data.value"
          :key="w.id"
        >
          <img
            v-if="w.cover"
            class="thumb"
            :src="smallestUrl(w.cover)"
            alt=""
            loading="lazy"
          >
          <NuxtLink
            class="name"
            :to="manage ? `/obras/${w.id}` : `/meu-grupo/${groupId}/obras/${w.id}`"
          >
            {{ w.title }}
          </NuxtLink>
          <PubBadge
            v-if="w.publicationStatus !== 'PUBLISHED'"
            :status="w.publicationStatus"
          />
          <UiButton
            v-if="manage"
            size="sm"
            variant="ghost"
            :disabled="busy"
            @click="remove(w)"
          >
            Tirar<span class="sr-only"> {{ w.title }}</span>
          </UiButton>
        </li>
      </ul>
    </StateBlock>
    <UiDialog
      v-if="manage"
      v-model:open="adding"
      title="Liberar obras para o grupo"
      size="md"
    >
      <WorkPicker
        v-model="picked"
        label="Obras escolhidas"
        :max="50"
      />
      <template #footer>
        <UiButton
          variant="ghost"
          @click="adding = false"
        >
          Cancelar
        </UiButton>
        <UiButton
          variant="primary"
          :loading="busy"
          :disabled="!picked.length"
          @click="add"
        >
          Liberar
        </UiButton>
      </template>
    </UiDialog>
  </section>
</template>

<style scoped>
.works {
  display: grid;
  gap: var(--space-3);
}

h2,
p {
  margin: 0;
}

ul {
  display: grid;
  gap: var(--space-2);
  margin: 0;
  padding: 0;
  list-style: none;
}

li {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
  align-items: center;
}

.name {
  flex: 1;
  min-width: 0;
  overflow-wrap: anywhere;
}
</style>
