<script setup lang="ts">
/** Searchable multi-select (checkbox list) for terms and creators. */
const props = defineProps<{ label: string, options: { id: string, name: string }[], id: string }>()
const model = defineModel<string[]>({ required: true })
const filter = ref('')
const visible = computed(() => {
  const f = filter.value.trim().toLowerCase()
  return f ? props.options.filter(o => o.name.toLowerCase().includes(f)) : props.options
})
const selected = computed(() => props.options.filter(o => model.value.includes(o.id)))
function toggle(id: string) {
  model.value = model.value.includes(id) ? model.value.filter(v => v !== id) : [...model.value, id]
}
</script>

<template>
  <fieldset class="picker">
    <legend class="label">
      {{ label }}
    </legend>
    <div
      v-if="selected.length"
      class="row chosen"
    >
      <button
        v-for="o in selected"
        :key="o.id"
        type="button"
        class="badge removable"
        :aria-label="`Remover ${o.name}`"
        @click="toggle(o.id)"
      >
        {{ o.name }} ×
      </button>
    </div>
    <label
      :for="`${id}-filtro`"
      class="sr-only"
    >Filtrar {{ label }}</label>
    <input
      :id="`${id}-filtro`"
      v-model="filter"
      class="input"
      type="search"
      :placeholder="`Filtrar ${label.toLowerCase()}…`"
    >
    <ul class="options">
      <li
        v-for="o in visible"
        :key="o.id"
      >
        <label>
          <input
            type="checkbox"
            :checked="model.includes(o.id)"
            @change="toggle(o.id)"
          > {{ o.name }}
        </label>
      </li>
      <li
        v-if="!visible.length"
        class="muted"
      >
        Nada encontrado.
      </li>
    </ul>
  </fieldset>
</template>

<style scoped>
.picker {
  border: 0;
  padding: 0;
  margin: 0 0 0.9rem;
  display: grid;
  gap: 0.35rem;
}

.options {
  list-style: none;
  margin: 0;
  padding: 0.35rem 0.5rem;
  max-height: 10rem;
  overflow: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--surface);
}

.removable {
  cursor: pointer;
  font: inherit;
  font-size: 0.8rem;
}
</style>
