<script setup lang="ts">
import { GROUP, SAVE_GROUP, SET_GROUP_LOGO } from '~/graphql/operations'
import { GROUP_STATUS, type GroupFull } from '~/utils/groups'
import { ACCEPT_ATTR, checkFiles } from '~/utils/upload'

const api = useApi()
const { upload } = useUpload()
const { confirm } = useConfirm()
const id = String(useRoute().params.id)
const detail = useAsync(async () => (await api.request<{ group: GroupFull | null }>(GROUP, { id })).group)
const group = computed(() => detail.data.value ?? null)
useHead(() => ({ title: `${group.value?.name ?? 'Grupo'} — Mangytoons Admin` }))
useTrail(() => [{ label: group.value?.name ?? '' }])

const busy = ref(false)
const error = ref<unknown>(null)
async function save(i: Record<string, unknown>) {
  busy.value = true
  error.value = null
  try {
    detail.data.value = (await api.request<{ saveGroup: GroupFull }>(SAVE_GROUP, { id, i })).saveGroup
    useToast().ok('Grupo salvo.')
  }
  catch (e) {
    error.value = e
  }
  busy.value = false
}

const sending = ref(false)
async function pick(e: Event) {
  const input = e.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (!file) return
  const problem = checkFiles([file])[0]
  if (problem) return useToast().error(new Error(`${problem.name}: ${problem.reason}`))
  sending.value = true
  await withFeedback(async () => {
    detail.data.value = (await upload<{ setGroupLogo: GroupFull }>(SET_GROUP_LOGO, { id, f: null }, [{ path: 'variables.f', file, name: file.name }])).setGroupLogo
  }, 'Imagem do grupo salva.')
  sending.value = false
}
async function removeLogo() {
  if (!await confirm({ title: 'Remover a imagem do grupo?', message: 'O grupo fica sem imagem até você enviar outra.', confirmLabel: 'Remover', danger: true })) return
  await withFeedback(async () => {
    detail.data.value = (await api.request<{ setGroupLogo: GroupFull }>(SET_GROUP_LOGO, { id, f: null })).setGroupLogo
  }, 'Imagem removida.')
}
const changing = ref(false)
</script>

<template>
  <StateBlock
    :pending="detail.pending.value && !group"
    :error="detail.error.value"
    :empty="!detail.pending.value && !group"
    empty-text="Grupo não encontrado."
    @retry="detail.refresh"
  >
    <template v-if="group">
      <div class="page-head">
        <div>
          <h1>{{ group.name }}</h1>
          <p class="muted facts">
            <UiBadge :tone="GROUP_STATUS[group.status].tone">
              {{ GROUP_STATUS[group.status].label }}
            </UiBadge>
            {{ group.workCount }} obra(s) · {{ group.chapterCount }} capítulo(s) no ar
          </p>
        </div>
        <UiButton @click="changing = true">
          Mudar a situação
        </UiButton>
      </div>
      <p
        v-if="group.statusNote"
        class="alert"
      >
        Motivo da situação atual: {{ group.statusNote }}
      </p>
      <div class="layout">
        <section
          class="card"
          aria-labelledby="h-grupo"
        >
          <h2 id="h-grupo">
            Sobre o grupo
          </h2>
          <GroupForm
            :group="group"
            :busy="busy"
            :error="error"
            @save="save"
          />
        </section>
        <section
          class="card logo"
          aria-labelledby="h-imagem"
        >
          <h2 id="h-imagem">
            Imagem
          </h2>
          <img
            v-if="group.logo"
            :src="group.logo.url"
            :alt="`Imagem de ${group.name}`"
            :width="group.logo.width"
            :height="group.logo.height"
          >
          <p
            v-else
            class="muted"
          >
            Sem imagem.
          </p>
          <div class="row-actions">
            <label
              class="btn btn-sm"
              :aria-disabled="sending || undefined"
            >
              {{ sending ? 'Enviando…' : group.logo ? 'Trocar imagem' : 'Escolher imagem' }}
              <input
                class="sr-only"
                type="file"
                :accept="ACCEPT_ATTR"
                :disabled="sending"
                @change="pick"
              >
            </label>
            <UiButton
              v-if="group.logo"
              size="sm"
              variant="danger"
              @click="removeLogo"
            >
              Remover
            </UiButton>
          </div>
          <p class="hint">
            Quadrada, com 400 px ou mais. É enviada na hora.
          </p>
        </section>
      </div>
      <GroupStatusDialog
        v-model:open="changing"
        :group="group"
        @changed="detail.data.value = $event"
      />
    </template>
  </StateBlock>
</template>

<style scoped>
.facts {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  align-items: center;
  margin: 0;
}

.layout {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 18rem;
  gap: var(--space-4);
  align-items: start;
}

.card h2 {
  margin: 0 0 var(--space-3);
}

.logo {
  display: grid;
  gap: var(--space-3);
  justify-items: start;
}

.logo h2,
.logo p {
  margin: 0;
}

.logo img {
  width: 8rem;
  height: 8rem;
  border-radius: var(--radius-md);
  object-fit: cover;
}

@media (width < 900px) {
  .layout {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
