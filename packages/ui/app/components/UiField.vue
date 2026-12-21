<script setup lang="ts">
/**
 * Label + control + hint + error. The control inside (UiInput, UiSelect,
 * UiTextarea) is wired automatically: id, aria-describedby, aria-invalid and
 * required. For other controls, use the slot props.
 */
const props = defineProps<{
  label: string
  hint?: string
  error?: string | null
  required?: boolean
  id?: string
  /** visually hide the label (it stays the accessible name) */
  hideLabel?: boolean
}>()

const uid = useId()
const id = computed(() => props.id ?? `field-${uid}`)
const hintId = computed(() => (props.hint ? `${id.value}-hint` : undefined))
const errorId = computed(() => (props.error ? `${id.value}-error` : undefined))
const describedBy = computed(() => [errorId.value, hintId.value].filter(Boolean).join(' ') || undefined)
const invalid = computed(() => !!props.error)

provide(uiFieldKey, { id, describedBy, invalid, required: computed(() => !!props.required) })
</script>

<template>
  <div class="field">
    <label
      :for="id"
      :class="{ 'sr-only': hideLabel }"
    >
      {{ label }}<span
        v-if="required"
        class="field-required"
        aria-hidden="true"
      >*</span>
    </label>
    <slot
      :id="id"
      :described-by="describedBy"
      :invalid="invalid"
    />
    <p
      v-if="hint"
      :id="hintId"
      class="hint"
    >
      {{ hint }}
    </p>
    <p
      v-if="error"
      :id="errorId"
      class="field-error"
    >
      {{ error }}
    </p>
  </div>
</template>
