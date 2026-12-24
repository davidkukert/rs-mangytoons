<script setup lang="ts">
import { CREDIT_CHAPTERS, GROUP_NAMES } from '~/graphql/operations'
import type { Connection } from '~/graphql/types'
import { chaptersBetween, MAX_CREDITS } from '~/utils/groups'

/** Says who translated the chapters of a work, many at once. */
interface Credited { id: string, number: number, displayNumber: string, groups?: { id: string, name: string }[] }
const props = defineProps<{ chapters: Credited[] }>()
const emit = defineEmits<{ changed: [] }>()
const api = useApi()
const { confirm } = useConfirm()

const open = ref(false)
const groups = useAsync(async () => {
  const all: { id: string, name: string }[] = []
  let after: string | null = null
  do {
    const { groups: g }: { groups: Connection<{ id: string, name: string }> } = await api.request(GROUP_NAMES, { after })
    all.push(...g.nodes)
    after = g.pageInfo.hasNextPage ? g.pageInfo.endCursor : null
  } while (after)
  return all
}, { immediate: false })
const from = ref('')
const to = ref('')
const picked = ref<string[]>([])
const without = computed(() => props.chapters.filter(c => !c.groups?.length))
const chosen = computed(() => chaptersBetween(props.chapters, from.value, to.value))
const names = (c: Credited) => c.groups?.map(g => g.name).join(', ') || 'sem crédito'
const busy = ref(false)

function start() {
  picked.value = []
  from.value = ''
  to.value = ''
  open.value = true
  void groups.refresh()
}
function all() {
  const numbers = props.chapters.map(c => c.number)
  from.value = String(Math.min(...numbers))
  to.value = String(Math.max(...numbers))
}
async function save() {
  const replaced = chosen.value.filter(c => c.groups?.length)
  if (!picked.value.length && !await confirm({
    title: 'Tirar os créditos?',
    message: `${chosen.value.length} capítulo(s) ficam sem dizer quem traduziu.`,
    confirmLabel: 'Tirar créditos',
    danger: true,
  })) return
  if (picked.value.length && replaced.some(c => c.groups!.some(g => !picked.value.includes(g.id))) && !await confirm({
    title: 'Trocar os créditos?',
    message: `${replaced.length} capítulo(s) já têm crédito, que será trocado pelo novo.`,
    confirmLabel: 'Trocar créditos',
  })) return
  busy.value = true
  const ids = chosen.value.map(c => c.id)
  const ok = await withFeedback(async () => {
    for (let i = 0; i < ids.length; i += 100) await api.request(CREDIT_CHAPTERS, { c: ids.slice(i, i + 100), g: picked.value })
  }, 'Créditos salvos.')
  busy.value = false
  emit('changed')
  if (ok) open.value = false
}
</script>

<template>
  <section
    class="card block"
    aria-labelledby="h-creditos"
  >
    <div class="row spread">
      <h2 id="h-creditos">
        Créditos de tradução
      </h2>
      <UiButton
        :disabled="!chapters.length"
        @click="start"
      >
        Creditar capítulos
      </UiButton>
    </div>
    <p class="muted">
      {{ !chapters.length ? 'Ainda não há capítulos.' : without.length ? `${without.length} de ${chapters.length} capítulo(s) sem crédito.` : 'Todos os capítulos têm crédito.' }}
    </p>
    <UiDialog
      v-model:open="open"
      title="Creditar capítulos"
      description="Quem traduziu aparece para os leitores."
      size="md"
      persistent
    >
      <form
        id="creditar"
        @submit.prevent="save"
      >
        <div class="range">
          <div class="field">
            <label for="cred-de">Do capítulo</label>
            <input
              id="cred-de"
              v-model="from"
              class="input"
              inputmode="decimal"
              required
            >
          </div>
          <div class="field">
            <label for="cred-ate">Até o capítulo</label>
            <input
              id="cred-ate"
              v-model="to"
              class="input"
              inputmode="decimal"
              aria-describedby="cred-dica"
            >
          </div>
          <UiButton @click="all">
            Todos
          </UiButton>
        </div>
        <p
          id="cred-dica"
          class="hint"
        >
          Para um só, preencha apenas o primeiro.
        </p>
        <p
          v-if="groups.error.value"
          class="field-error"
          role="alert"
        >
          {{ errorMessage(groups.error.value) }}
        </p>
        <UiMultiCombobox
          id="cred-grupos"
          v-model="picked"
          label="Grupos"
          noun="grupo"
          :options="groups.data.value ?? []"
          :hint="`Até ${MAX_CREDITS}, para trabalhos em conjunto. Sem nenhum, o crédito é retirado.`"
        />
        <div aria-live="polite">
          <p class="count">
            {{ chosen.length }} capítulo(s) escolhido(s)
          </p>
        </div>
        <ul
          v-if="chosen.length"
          aria-label="Capítulos escolhidos"
          tabindex="0"
        >
          <li
            v-for="c in chosen"
            :key="c.id"
          >
            Capítulo {{ c.displayNumber }} <span class="muted">({{ names(c) }})</span>
          </li>
        </ul>
      </form>
      <template #footer>
        <UiButton
          variant="ghost"
          @click="open = false"
        >
          Cancelar
        </UiButton>
        <UiButton
          type="submit"
          form="creditar"
          variant="primary"
          :loading="busy"
          :disabled="!chosen.length || picked.length > MAX_CREDITS"
        >
          Salvar créditos
        </UiButton>
      </template>
    </UiDialog>
  </section>
</template>

<style scoped>
form {
  display: grid;
  gap: var(--space-3);
}

h2,
.muted,
.hint,
.count,
.field {
  margin: 0;
}

.block {
  display: grid;
  gap: var(--space-2);
  margin-bottom: 1.25rem;
}

.range {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
  align-items: end;
}

.range .input {
  width: 7rem;
}

ul {
  max-height: 12rem;
  margin: 0;
  padding: var(--space-2) var(--space-3);
  overflow-y: auto;
  border-radius: var(--radius-md);
  background: var(--surface-2);
  list-style: none;
}
</style>
