<script setup lang="ts">
import { FEATURED_SELECTION, SET_FEATURED } from '~/graphql/operations'
import { orderChanged } from '~/utils/reorder'
import { MAX_FEATURED, type ShowcaseWork } from '~/utils/showcase'

/** Works of the home page carousel. Empty: the most popular ones. */
const api = useApi()
const saved = ref<ShowcaseWork[]>([])
const works = ref<ShowcaseWork[]>([])
const { pending, error, refresh } = useAsync(async () => {
  saved.value = (await api.request<{ featuredSelection: ShowcaseWork[] }>(FEATURED_SELECTION)).featuredSelection
  works.value = saved.value
  return true
})
const changed = computed(() => orderChanged(saved.value.map(w => w.id), works.value.map(w => w.id)))
const hidden = computed(() => works.value.filter(w => w.publicationStatus !== 'PUBLISHED').length)
const saving = ref(false)

async function save() {
  saving.value = true
  await withFeedback(async () => {
    const d = await api.request<{ works: ShowcaseWork[] }>(SET_FEATURED, { ids: works.value.map(w => w.id) })
    saved.value = d.works
    works.value = d.works
  }, works.value.length ? 'Destaques salvos.' : 'Destaques automáticos de novo.')
  saving.value = false
}
</script>

<template>
  <StateBlock
    :pending="pending && !saved.length"
    :error="error"
    @retry="refresh"
  >
    <div class="panel">
      <p class="muted lead">
        As obras do carrossel no topo do início, na ordem abaixo.
        {{ works.length ? 'Sem nenhuma, aparecem as mais populares.' : 'Nenhuma escolhida: aparecem as mais populares.' }}
      </p>
      <WorkPicker
        v-model="works"
        label="Destaques"
        :max="MAX_FEATURED"
      />
      <p
        v-if="hidden"
        class="hint"
      >
        Obras não publicadas ficam guardadas aqui e só aparecem aos leitores depois de publicadas.
      </p>
      <div class="buttons">
        <UiButton
          variant="primary"
          :loading="saving"
          :disabled="!changed"
          @click="save"
        >
          Salvar destaques
        </UiButton>
        <UiButton
          v-if="changed"
          variant="ghost"
          @click="works = saved"
        >
          Desfazer
        </UiButton>
      </div>
    </div>
  </StateBlock>
</template>

<style scoped>
.panel {
  display: grid;
  gap: var(--space-4);
  max-width: 48rem;
}

.lead,
.panel > .hint {
  margin: 0;
}

.buttons {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}
</style>
