<script setup lang="ts">
import {
  MAX_WIDTH_MAX, MAX_WIDTH_MIN, MAX_WIDTH_STEP, ZOOM_MAX, ZOOM_MIN, ZOOM_STEP,
  type ReaderAppearance, type ReaderDirection, type ReaderFit, type ReaderMode,
} from '~/utils/reader'

/**
 * Reading settings (in a non-modal drawer: every change shows immediately on
 * the page behind). Stored per browser by useReaderSettings.
 */
const props = defineProps<{
  /** the effective mode and direction (settings may say "follow the work") */
  mode: ReaderMode
  direction: ReaderDirection
  /** double pages need a wide landscape screen */
  canDouble: boolean
}>()
const settings = useReaderSettings()

const MODES: { value: ReaderMode, label: string }[] = [
  { value: 'vertical', label: 'Vertical (rolagem)' },
  { value: 'paged', label: 'Página a página' },
  { value: 'double', label: 'Página dupla' },
  { value: 'horizontal', label: 'Horizontal (rolagem)' },
]
const DIRECTIONS: { value: ReaderDirection, label: string }[] = [
  { value: 'ltr', label: 'Esquerda → direita' },
  { value: 'rtl', label: 'Direita → esquerda' },
]
const FITS: { value: ReaderFit, label: string }[] = [
  { value: 'screen', label: 'Automático' },
  { value: 'width', label: 'Largura' },
  { value: 'height', label: 'Página inteira' },
  { value: 'original', label: 'Original' },
]
const LOOKS: { value: ReaderAppearance, label: string }[] = [
  { value: 'dark', label: 'Escuro' },
  { value: 'light', label: 'Claro' },
  { value: 'sepia', label: 'Sépia' },
  { value: 'site', label: 'Igual ao site' },
]

const followsWork = computed(() => settings.value.mode === null && settings.value.direction === null)
function zoom(delta: number) {
  settings.value.zoom = Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, settings.value.zoom + delta))
}
</script>

<template>
  <div class="reader-settings">
    <fieldset>
      <legend>Modo de leitura</legend>
      <div class="segmented">
        <label
          v-for="m in MODES"
          :key="m.value"
          :class="{ disabled: m.value === 'double' && !canDouble }"
        >
          <input
            type="radio"
            name="modo"
            :value="m.value"
            :checked="props.mode === m.value"
            :disabled="m.value === 'double' && !canDouble"
            @change="settings.mode = m.value"
          >
          <span>{{ m.label }}</span>
        </label>
      </div>
      <p
        v-if="!canDouble"
        class="hint"
      >
        Página dupla fica disponível em telas largas na horizontal.
      </p>
    </fieldset>

    <fieldset>
      <legend>Direção</legend>
      <div class="segmented">
        <label
          v-for="d in DIRECTIONS"
          :key="d.value"
        >
          <input
            type="radio"
            name="direcao"
            :value="d.value"
            :checked="props.direction === d.value"
            @change="settings.direction = d.value"
          >
          <span>{{ d.label }}</span>
        </label>
      </div>
    </fieldset>

    <fieldset>
      <legend>Ajuste da página</legend>
      <div class="segmented">
        <label
          v-for="f in FITS"
          :key="f.value"
        >
          <input
            v-model="settings.fit"
            type="radio"
            name="ajuste"
            :value="f.value"
          >
          <span>{{ f.label }}</span>
        </label>
      </div>
    </fieldset>

    <div
      v-if="mode === 'vertical'"
      class="field"
    >
      <label
        class="label"
        for="largura-coluna"
      >Largura máxima da coluna: {{ settings.maxWidth }}&nbsp;px</label>
      <input
        id="largura-coluna"
        v-model.number="settings.maxWidth"
        class="range"
        type="range"
        :min="MAX_WIDTH_MIN"
        :max="MAX_WIDTH_MAX"
        :step="MAX_WIDTH_STEP"
      >
    </div>

    <fieldset>
      <legend>Zoom: {{ settings.zoom }}%</legend>
      <div class="zoom">
        <button
          class="btn btn-sm"
          type="button"
          aria-label="Diminuir zoom"
          :disabled="settings.zoom <= ZOOM_MIN"
          @click="zoom(-ZOOM_STEP)"
        >
          −
        </button>
        <button
          class="btn btn-sm"
          type="button"
          @click="settings.zoom = 100"
        >
          100%
        </button>
        <button
          class="btn btn-sm"
          type="button"
          aria-label="Aumentar zoom"
          :disabled="settings.zoom >= ZOOM_MAX"
          @click="zoom(ZOOM_STEP)"
        >
          +
        </button>
      </div>
    </fieldset>

    <fieldset>
      <legend>Aparência</legend>
      <div class="segmented">
        <label
          v-for="l in LOOKS"
          :key="l.value"
        >
          <input
            v-model="settings.appearance"
            type="radio"
            name="aparencia"
            :value="l.value"
          >
          <span>{{ l.label }}</span>
        </label>
      </div>
    </fieldset>

    <div class="checks">
      <label class="check">
        <input
          v-model="settings.gap"
          type="checkbox"
        > Espaço entre páginas
      </label>
      <label class="check">
        <input
          v-model="settings.autoAdvance"
          type="checkbox"
        > Abrir o próximo capítulo ao terminar
      </label>
      <label class="check">
        <input
          v-model="settings.saveData"
          type="checkbox"
          aria-describedby="economizar-dados"
        > Economizar dados
      </label>
      <p
        id="economizar-dados"
        class="hint"
      >
        Páginas mais leves, com um pouco menos de nitidez. Vale também para os próximos downloads.
      </p>
    </div>

    <UiButton
      size="sm"
      variant="ghost"
      :disabled="followsWork"
      @click="settings.mode = null; settings.direction = null"
    >
      Usar modo e direção da obra
    </UiButton>
  </div>
</template>

<style scoped>
.reader-settings {
  display: grid;
  gap: var(--space-5);
}

fieldset {
  border: 0;
  margin: 0;
  padding: 0;
  min-width: 0;
}

legend {
  padding: 0;
  margin-bottom: var(--space-2);
  font-size: var(--text-sm);
  font-weight: var(--weight-semibold);
}

/* radio buttons drawn as a segmented control */
.segmented {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1);
  padding: var(--space-1);
  border-radius: var(--radius-md);
  background: var(--surface-2);
}

.segmented label {
  position: relative;
  flex: 1 1 auto;
}

.segmented input {
  position: absolute;
  opacity: 0;
  inset: 0;
  margin: 0;
  cursor: pointer;
}

.segmented span {
  display: block;
  padding: var(--space-1-5) var(--space-3);
  border-radius: var(--radius-sm);
  font-size: var(--text-sm);
  font-weight: var(--weight-medium);
  text-align: center;
  color: var(--muted);
  white-space: nowrap;
}

.segmented input:checked + span {
  background: var(--surface);
  color: var(--fg);
  box-shadow: var(--shadow-sm);
}

.segmented input:focus-visible + span {
  outline: 2px solid var(--focus);
  outline-offset: 1px;
}

.segmented label.disabled span {
  opacity: 0.6;
}

.segmented input:disabled {
  cursor: not-allowed;
}

.hint {
  margin: var(--space-1) 0 0;
  font-size: var(--text-xs);
  color: var(--muted);
}

.field {
  margin: 0;
}

.range {
  width: 100%;
  accent-color: var(--accent);
}

.zoom {
  display: flex;
  gap: var(--space-2);
}

.checks {
  display: grid;
  gap: var(--space-2);
}

.check {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  font-size: var(--text-sm);
}
</style>
