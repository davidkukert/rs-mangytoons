<script setup lang="ts">
import { ApiError } from '#web-core/graphql'

/** Inline create/edit form for terms and creators. */
const props = defineProps<{
  initial?: { name: string, slug: string, description?: string, altNames?: string[], bio?: string } | null
  kind: 'term' | 'creator'
  error?: unknown
  busy?: boolean
}>()
const emit = defineEmits<{ save: [input: Record<string, unknown>], cancel: [] }>()
const form = reactive({
  name: props.initial?.name ?? '',
  slug: props.initial?.slug ?? '',
  description: props.initial?.description ?? '',
  altNames: props.initial?.altNames?.join(', ') ?? '',
  bio: props.initial?.bio ?? '',
})
const fieldError = (f: string) => (props.error instanceof ApiError ? props.error.fieldError(f) : undefined)
const generalError = computed(() => props.error && !(props.error instanceof ApiError && props.error.fields.length))
function submit() {
  const base = { name: form.name.trim(), slug: form.slug.trim() || undefined }
  emit('save', props.kind === 'term'
    ? { ...base, description: form.description.trim() }
    : { ...base, bio: form.bio.trim(), altNames: form.altNames.split(',').map(s => s.trim()).filter(Boolean) })
}
</script>

<template>
  <form
    class="card editor"
    @submit.prevent="submit"
  >
    <p
      v-if="generalError"
      class="alert alert-error"
      role="alert"
    >
      {{ errorMessage(error) }}
    </p>
    <div class="grid-2">
      <div class="field">
        <label for="ne-name">Nome *</label>
        <input
          id="ne-name"
          v-model="form.name"
          class="input"
          maxlength="120"
          required
          :aria-invalid="!!fieldError('name')"
        >
        <span class="field-error">{{ fieldError('name') }}</span>
      </div>
      <div class="field">
        <label for="ne-slug">Slug</label>
        <input
          id="ne-slug"
          v-model="form.slug"
          class="input"
          maxlength="120"
          placeholder="gerado a partir do nome"
          :aria-invalid="!!fieldError('slug')"
        >
        <span class="field-error">{{ fieldError('slug') }}</span>
      </div>
    </div>
    <div
      v-if="kind === 'term'"
      class="field"
    >
      <label for="ne-desc">Descrição</label>
      <textarea
        id="ne-desc"
        v-model="form.description"
        class="input"
        rows="2"
        maxlength="2000"
      />
    </div>
    <template v-else>
      <div class="field">
        <label for="ne-alt">Outros nomes (separados por vírgula)</label>
        <input
          id="ne-alt"
          v-model="form.altNames"
          class="input"
        >
      </div>
      <div class="field">
        <label for="ne-bio">Biografia</label>
        <textarea
          id="ne-bio"
          v-model="form.bio"
          class="input"
          rows="3"
          maxlength="5000"
        />
      </div>
    </template>
    <div class="row">
      <button
        class="btn btn-primary"
        :disabled="busy || !form.name.trim()"
      >
        Salvar
      </button>
      <button
        type="button"
        class="btn"
        @click="emit('cancel')"
      >
        Cancelar
      </button>
    </div>
  </form>
</template>

<style scoped>
.editor {
  margin-bottom: 1rem;
}
</style>
