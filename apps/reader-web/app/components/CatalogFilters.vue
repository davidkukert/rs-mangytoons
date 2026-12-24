<script setup lang="ts">
import type { Term } from '~/graphql/types'

/**
 * Catalog filter groups (title search, type, status, genres, tags). Rendered in the
 * desktop sidebar or the mobile drawer: only one of them at a time, so the
 * field ids stay unique.
 */
const search = defineModel<string>('search', { required: true })
/** genres to leave out */
const without = defineModel<string[]>('without', { required: true })
const tags = defineModel<string[]>('tags', { required: true })
/** who translated */
const group = defineModel<string>('group', { required: true })
const props = defineProps<{
  types: string[]
  statuses: string[]
  genres: string[]
  genreOptions: Term[]
  tagOptions: Term[]
  groupOptions: { id: string, name: string }[]
}>()
const emit = defineEmits<{ toggle: [key: 'tipo' | 'status' | 'genero', value: string] }>()
const otherGenres = computed(() => props.genreOptions.filter(g => !props.genres.includes(g.id)))
</script>

<template>
  <div class="catalog-filters">
    <div class="field">
      <label
        class="label"
        for="q"
      >Buscar por título</label>
      <input
        id="q"
        v-model="search"
        class="input"
        type="search"
        maxlength="200"
        placeholder="Ex.: dragão"
      >
    </div>
    <fieldset>
      <legend>Tipo</legend>
      <div class="chips">
        <UiChip
          v-for="(label, key) in WORK_TYPE_LABEL"
          :key="key"
          :pressed="types.includes(key)"
          @click="emit('toggle', 'tipo', key)"
        >
          {{ label }}
        </UiChip>
      </div>
    </fieldset>
    <fieldset>
      <legend>Situação</legend>
      <div class="chips">
        <UiChip
          v-for="(label, key) in WORK_STATUS_LABEL"
          :key="key"
          :pressed="statuses.includes(key)"
          @click="emit('toggle', 'status', key)"
        >
          {{ label }}
        </UiChip>
      </div>
    </fieldset>
    <fieldset v-if="genreOptions.length">
      <legend>Gêneros</legend>
      <div class="chips">
        <UiChip
          v-for="g in genreOptions"
          :key="g.id"
          :pressed="genres.includes(g.id)"
          @click="emit('toggle', 'genero', g.id)"
        >
          {{ g.name }}
        </UiChip>
      </div>
    </fieldset>
    <UiMultiCombobox
      v-if="genreOptions.length"
      id="sem-generos"
      v-model="without"
      label="Sem estes gêneros"
      :options="otherGenres"
      placeholder="Escolher gêneros…"
      noun="gênero"
    />
    <UiMultiCombobox
      v-if="tagOptions.length"
      id="tags"
      v-model="tags"
      label="Tags"
      :options="tagOptions"
      placeholder="Escolher tags…"
      noun="tag"
    />
    <div
      v-if="groupOptions.length"
      class="field"
    >
      <label
        class="label"
        for="grupo"
      >Traduzido por</label>
      <select
        id="grupo"
        v-model="group"
        class="input"
      >
        <option value="">
          Qualquer grupo
        </option>
        <option
          v-for="g in groupOptions"
          :key="g.id"
          :value="g.id"
        >
          {{ g.name }}
        </option>
      </select>
    </div>
  </div>
</template>

<style scoped>
.catalog-filters {
  display: grid;
  gap: var(--space-5);
}

.field {
  margin: 0;
}

fieldset {
  border: 0;
  padding: 0;
  margin: 0;
  min-width: 0;
}

legend {
  padding: 0;
  margin-bottom: var(--space-2);
  font-size: var(--text-sm);
  font-weight: var(--weight-semibold);
}

.chips {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}
</style>
