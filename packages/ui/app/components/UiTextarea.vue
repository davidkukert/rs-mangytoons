<script setup lang="ts">
/** Multi-line text. Extra attributes go to the <textarea>. */
defineOptions({ inheritAttrs: false })

const model = defineModel<string | null>()
defineProps<{ invalid?: boolean }>()
const field = inject(uiFieldKey, null)
</script>

<template>
  <textarea
    :id="field?.id.value"
    v-model="model"
    class="input"
    :aria-describedby="field?.describedBy.value"
    :aria-invalid="invalid || field?.invalid.value || undefined"
    :required="field?.required.value || undefined"
    v-bind="$attrs"
  />
</template>
