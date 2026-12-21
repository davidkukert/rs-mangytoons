<script setup lang="ts" generic="T extends string | number">
/**
 * Native <select> (best keyboard and screen-reader support on every
 * platform). Pass `options` or <option> elements in the default slot.
 */
defineOptions({ inheritAttrs: false })

const model = defineModel<T | null>()
withDefaults(defineProps<{
  options?: UiOption<T>[]
  placeholder?: string
  size?: 'sm' | 'md'
  invalid?: boolean
}>(), { size: 'md' })

const field = inject(uiFieldKey, null)
</script>

<template>
  <select
    :id="field?.id.value"
    v-model="model"
    class="input"
    :class="{ 'input-sm': size === 'sm' }"
    :aria-describedby="field?.describedBy.value"
    :aria-invalid="invalid || field?.invalid.value || undefined"
    :required="field?.required.value || undefined"
    v-bind="$attrs"
  >
    <option
      v-if="placeholder"
      :value="null"
      disabled
    >
      {{ placeholder }}
    </option>
    <slot>
      <option
        v-for="o in options"
        :key="o.value"
        :value="o.value"
        :disabled="o.disabled"
      >
        {{ o.label }}
      </option>
    </slot>
  </select>
</template>
