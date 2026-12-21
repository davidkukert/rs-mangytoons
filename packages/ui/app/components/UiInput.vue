<script setup lang="ts">
import type { Component } from 'vue'

/** Text-like input. Extra attributes (type, placeholder, autocomplete...) go to the <input>. */
defineOptions({ inheritAttrs: false })

const model = defineModel<string | number | null>()
withDefaults(defineProps<{
  size?: 'sm' | 'md'
  invalid?: boolean
  /** leading decorative icon */
  icon?: Component
}>(), { size: 'md' })

const field = inject(uiFieldKey, null)
</script>

<template>
  <span
    class="ui-input"
    :class="{ 'has-icon': icon }"
  >
    <component
      :is="icon"
      v-if="icon"
      class="ui-input-icon"
      :size="size === 'sm' ? 16 : 18"
      aria-hidden="true"
    />
    <input
      :id="field?.id.value"
      v-model="model"
      class="input"
      :class="{ 'input-sm': size === 'sm' }"
      :aria-describedby="field?.describedBy.value"
      :aria-invalid="invalid || field?.invalid.value || undefined"
      :required="field?.required.value || undefined"
      v-bind="$attrs"
    >
  </span>
</template>

<style scoped>
.ui-input {
  position: relative;
  display: block;
}

.ui-input-icon {
  position: absolute;
  left: var(--space-3);
  top: 50%;
  transform: translateY(-50%);
  color: var(--subtle);
  pointer-events: none;
}

.has-icon .input {
  padding-left: var(--space-10);
}
</style>
