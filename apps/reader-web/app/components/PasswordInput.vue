<script setup lang="ts">
import { Eye, EyeOff } from 'lucide-vue-next'

/**
 * Password input with a show/hide button. Inside UiField it is wired like
 * UiInput (id, description, invalid, required). Extra attributes go to the
 * <input> (autocomplete, minlength...).
 */
defineOptions({ inheritAttrs: false })
const model = defineModel<string>({ default: '' })
/** more descriptions (e.g. the strength meter), after the field's error and hint */
const props = defineProps<{ alsoDescribedBy?: string }>()
const field = inject(uiFieldKey, null)
const describedBy = computed(() => [field?.describedBy.value, props.alsoDescribedBy].filter(Boolean).join(' ') || undefined)
const visible = ref(false)
</script>

<template>
  <span class="password-input">
    <input
      :id="field?.id.value"
      v-model="model"
      class="input"
      :type="visible ? 'text' : 'password'"
      :aria-describedby="describedBy"
      :aria-invalid="field?.invalid.value || undefined"
      :required="field?.required.value || undefined"
      spellcheck="false"
      autocapitalize="off"
      v-bind="$attrs"
    >
    <button
      class="toggle"
      type="button"
      :aria-pressed="visible"
      :aria-controls="field?.id.value"
      aria-label="Mostrar a senha"
      :title="visible ? 'Ocultar a senha' : 'Mostrar a senha'"
      @click="visible = !visible"
    >
      <component
        :is="visible ? EyeOff : Eye"
        :size="18"
        aria-hidden="true"
      />
    </button>
  </span>
</template>

<style scoped>
.password-input {
  position: relative;
  display: block;
}

.password-input .input {
  padding-right: calc(var(--control-h) + var(--space-1));
}

.toggle {
  position: absolute;
  top: 50%;
  right: var(--space-1);
  transform: translateY(-50%);
  display: grid;
  place-items: center;
  width: var(--control-h-sm);
  height: var(--control-h-sm);
  border: 0;
  border-radius: var(--radius-sm);
  background: none;
  color: var(--muted);
  cursor: pointer;
}

.toggle:hover {
  background: var(--surface-2);
  color: var(--fg);
}
</style>
