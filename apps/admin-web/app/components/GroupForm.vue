<script setup lang="ts">
import { Plus, X } from 'lucide-vue-next'
import { linkProblem, MAX_LINKS, type GroupFull } from '~/utils/groups'

/** What readers see about a group. */
const props = defineProps<{ group: GroupFull, busy?: boolean, error?: unknown, /** who leads doesn't change the name */ leader?: boolean }>()
const emit = defineEmits<{ save: [input: Record<string, unknown>] }>()

const from = (g: GroupFull) => ({
  name: g.name,
  slug: g.slug,
  description: g.description,
  donationUrl: g.donationUrl ?? '',
  links: g.links.map(l => ({ ...l })),
})
const form = reactive(from(props.group))
watch(() => props.group, g => Object.assign(form, from(g)))
const tried = ref(false)
const problems = computed(() => form.links.map(l => (!l.label.trim() ? 'Escreva o nome do link.' : !l.url.trim() ? 'Escreva o endereço.' : linkProblem(l.url))))
const donation = computed(() => linkProblem(form.donationUrl))
const root = useTemplateRef<HTMLFormElement>('root')

async function submit() {
  tried.value = true
  if (donation.value || problems.value.some(Boolean)) {
    await nextTick()
    root.value?.querySelector<HTMLElement>('[aria-invalid=true]')?.focus()
    return
  }
  tried.value = false
  emit('save', { ...form, links: form.links.map(l => ({ label: l.label, url: l.url })) })
}
async function add() {
  form.links.push({ label: '', url: '' })
  await nextTick()
  document.getElementById(`link-nome-${form.links.length - 1}`)?.focus()
}
async function remove(i: number) {
  form.links.splice(i, 1)
  await nextTick()
  document.getElementById('link-novo')?.focus()
}
</script>

<template>
  <form
    ref="root"
    novalidate
    @submit.prevent="submit"
  >
    <UiField
      v-if="!leader"
      v-slot="f"
      label="Nome"
    >
      <input
        :id="f.id"
        v-model="form.name"
        class="input"
        maxlength="80"
      >
    </UiField>
    <UiField
      v-if="!leader"
      v-slot="f"
      label="Endereço da página"
      hint="Só letras, números e traços. Mudar quebra os links já compartilhados."
    >
      <input
        :id="f.id"
        v-model="form.slug"
        class="input"
        maxlength="120"
        :aria-describedby="f.describedBy"
      >
    </UiField>
    <UiField
      v-slot="f"
      label="Descrição"
    >
      <textarea
        :id="f.id"
        v-model="form.description"
        class="input"
        rows="5"
        maxlength="2000"
      />
    </UiField>
    <fieldset>
      <legend>Links do grupo</legend>
      <p class="hint">
        Site, Discord, redes sociais. Até {{ MAX_LINKS }}.
      </p>
      <div
        v-for="(l, i) in form.links"
        :key="i"
        class="link"
      >
        <div class="field">
          <label :for="`link-nome-${i}`">Nome do link {{ i + 1 }}</label>
          <input
            :id="`link-nome-${i}`"
            v-model="l.label"
            class="input"
            maxlength="40"
            :aria-invalid="(tried && !l.label.trim()) || undefined"
            :aria-describedby="tried && problems[i] ? `link-erro-${i}` : undefined"
          >
        </div>
        <div class="field grow">
          <label :for="`link-url-${i}`">Endereço do link {{ i + 1 }}</label>
          <input
            :id="`link-url-${i}`"
            v-model="l.url"
            class="input"
            type="url"
            maxlength="300"
            placeholder="https://"
            :aria-invalid="(tried && !!l.label.trim() && !!problems[i]) || undefined"
            :aria-describedby="tried && problems[i] ? `link-erro-${i}` : undefined"
          >
        </div>
        <UiButton
          variant="ghost"
          :icon="X"
          :aria-label="`Remover o link ${i + 1}`"
          @click="remove(i)"
        />
        <p
          v-if="tried && problems[i]"
          :id="`link-erro-${i}`"
          class="field-error"
        >
          {{ problems[i] }}
        </p>
      </div>
      <UiButton
        id="link-novo"
        size="sm"
        :icon="Plus"
        :disabled="form.links.length >= MAX_LINKS"
        @click="add"
      >
        Adicionar link
      </UiButton>
    </fieldset>
    <UiField
      v-slot="f"
      label="Link de doação para o grupo"
      hint="Fora do site e direto para o grupo. O site não recebe nem responde por esse dinheiro."
      :error="tried ? donation : null"
    >
      <input
        :id="f.id"
        v-model="form.donationUrl"
        class="input"
        type="url"
        maxlength="300"
        placeholder="https://"
        :aria-describedby="f.describedBy"
        :aria-invalid="f.invalid || undefined"
      >
    </UiField>
    <p
      v-if="error"
      class="field-error"
      role="alert"
    >
      {{ errorMessage(error) }}
    </p>
    <div>
      <UiButton
        type="submit"
        variant="primary"
        :loading="busy"
      >
        Salvar
      </UiButton>
    </div>
  </form>
</template>

<style scoped>
form,
fieldset {
  display: grid;
  gap: var(--space-3);
}

form :deep(.field) {
  margin: 0;
}

fieldset {
  justify-items: start;
  min-width: 0;
  margin: 0;
  padding: 0;
  border: 0;
}

legend {
  padding: 0;
  font-weight: var(--weight-semibold);
}

.hint {
  margin: 0;
}

.link {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  align-items: end;
  width: 100%;
}

.grow {
  flex: 1 1 14rem;
}

.link .field-error {
  flex-basis: 100%;
  margin: 0;
}
</style>
