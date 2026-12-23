<script setup lang="ts">
import { UsersRound } from 'lucide-vue-next'
import { longDay, niceMax, shortDay } from '~/utils/dashboard'

/**
 * Something counted per day (or week): one series, so one color and no legend. Columns
 * grow from a single baseline (≤ 24px, rounded top); the axis has three
 * recessive gridlines. Hover or keyboard (arrows inside the chart) shows the
 * day's value; the table below the chart has every number without hovering.
 */
const props = defineProps<{
  points: { day: string, value: number }[]
  /** what is counted, for the accessible name and tooltip ("leitores") */
  unit: string
  /** each point is a week, named by its first day */
  byWeek?: boolean
  /** dims the chart while new data loads (the frame stays) */
  stale?: boolean
}>()

const max = computed(() => niceMax(Math.max(0, ...props.points.map(p => p.value))))
const ticks = computed(() => [max.value, max.value / 2, 0])
const empty = computed(() => props.points.every(p => p.value === 0))
const total = computed(() => props.points.reduce((t, p) => t + p.value, 0))
const peak = computed(() => props.points.reduce<{ day: string, value: number } | null>((b, p) => (!b || p.value > b.value ? p : b), null))

/** x labels: first, middle and last day */
const labels = computed(() => {
  const n = props.points.length
  if (!n) return []
  const idx = [...new Set([0, Math.floor((n - 1) / 2), n - 1])]
  return idx.map(i => ({
    i,
    text: shortDay(props.points[i]!.day),
    // the ends align to the plot edges; the middle one is centered on its column
    style: i === 0 ? { left: '0' } : i === n - 1 ? { right: '0' } : { left: `${((i + 0.5) / n) * 100}%`, transform: 'translateX(-50%)' },
  }))
})

const active = ref<number | null>(null)
const hovered = computed(() => (active.value === null ? null : props.points[active.value] ?? null))

function onKey(e: KeyboardEvent) {
  const n = props.points.length
  if (!n) return
  const cur = active.value ?? n - 1
  const next = { ArrowRight: cur + 1, ArrowLeft: cur - 1, Home: 0, End: n - 1 }[e.key]
  if (next === undefined) return
  e.preventDefault()
  active.value = Math.min(n - 1, Math.max(0, next))
}

const nameOf = (day: string) => (props.byWeek ? `semana de ${longDay(day)}` : longDay(day))

const summary = computed(() => {
  if (empty.value) return `Sem ${props.unit} no período`
  return `${props.unit} por ${props.byWeek ? 'semana' : 'dia'}: ${total.value.toLocaleString('pt-BR')} no período, pico de ${peak.value!.value} em ${nameOf(peak.value!.day)}. Use as setas para ver cada ${props.byWeek ? 'semana' : 'dia'}.`
})
</script>

<template>
  <figure
    class="activity-chart"
    :class="{ stale }"
  >
    <div class="frame">
      <div
        class="y-axis"
        aria-hidden="true"
      >
        <span
          v-for="t in ticks"
          :key="t"
        >{{ t.toLocaleString('pt-BR') }}</span>
      </div>
      <div
        class="plot"
        tabindex="0"
        role="img"
        :aria-label="summary"
        @keydown="onKey"
        @blur="active = null"
        @pointerleave="active = null"
      >
        <div
          class="grid"
          aria-hidden="true"
        >
          <span
            v-for="t in ticks"
            :key="t"
            class="line"
          />
        </div>
        <div
          class="columns"
          aria-hidden="true"
        >
          <div
            v-for="(p, i) in points"
            :key="p.day"
            class="slot"
            :class="{ active: active === i }"
            @pointerenter="active = i"
          >
            <span
              v-if="p.value"
              class="col"
              :style="{ height: `${(p.value / max) * 100}%` }"
            />
          </div>
        </div>
        <div
          v-if="hovered && active !== null"
          class="tip"
          :style="{ left: `${((active + 0.5) / points.length) * 100}%` }"
          aria-live="polite"
        >
          <span><strong>{{ hovered.value.toLocaleString('pt-BR') }}</strong> {{ unit }}</span>
          <span class="tip-day">{{ nameOf(hovered.day) }}</span>
        </div>
        <div
          v-if="empty"
          class="empty"
        >
          <UsersRound
            :size="20"
            aria-hidden="true"
          />
          Sem {{ unit }} no período
        </div>
      </div>
      <div
        class="x-axis"
        aria-hidden="true"
      >
        <span
          v-for="l in labels"
          :key="l.i"
          :style="l.style"
        >{{ l.text }}</span>
      </div>
    </div>
    <figcaption
      v-if="$slots.default"
      class="caption"
    >
      <slot />
    </figcaption>
  </figure>
</template>

<style scoped>
.activity-chart {
  margin: 0;
  transition: opacity var(--duration-fast) var(--ease-out);
}

.activity-chart.stale {
  opacity: 0.5;
}

.frame {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  grid-template-rows: 11rem auto;
  column-gap: var(--space-2);
}

.y-axis {
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  align-items: flex-end;
  margin-block: calc(var(--text-xs) * -0.6);
  color: var(--muted);
  font-size: var(--text-xs);
  font-variant-numeric: tabular-nums;
}

.plot {
  position: relative;
  border-radius: var(--radius-xs);
}

.plot:focus-visible {
  outline: 2px solid var(--focus);
  outline-offset: 4px;
}

.grid {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  pointer-events: none;
}

.line {
  border-top: var(--border-width) dashed var(--border);
}

.line:last-child {
  border-top-style: solid;
  border-color: var(--border-strong);
}

.columns {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: stretch;
}

/* each day is a full-height hit target; the painted column is thinner */
.slot {
  display: flex;
  flex: 1;
  align-items: flex-end;
  justify-content: center;
  padding-inline: 1px;
}

.col {
  width: min(24px, 100%);
  min-height: 2px;
  border-radius: var(--radius-xs) var(--radius-xs) 0 0;
  background: var(--accent);
}

.slot.active .col {
  background: var(--accent-hover);
  outline: 2px solid var(--surface);
}

.slot.active {
  background: color-mix(in srgb, var(--fg) 5%, transparent);
}

.tip {
  position: absolute;
  bottom: calc(100% + var(--space-1));
  z-index: var(--z-raised);
  display: grid;
  transform: translateX(-50%);
  padding: var(--space-1-5) var(--space-2);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--surface);
  box-shadow: var(--shadow-md);
  font-size: var(--text-sm);
  white-space: nowrap;
  pointer-events: none;
}

.tip strong {
  font-size: var(--text-base);
}

.tip-day {
  color: var(--muted);
  font-size: var(--text-xs);
}

.empty {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: var(--space-2);
  color: var(--muted);
  font-weight: var(--weight-medium);
}

.x-axis {
  position: relative;
  grid-column: 2;
  height: 1.5rem;
  color: var(--muted);
  font-size: var(--text-xs);
}

.x-axis span {
  position: absolute;
  top: var(--space-1);
  white-space: nowrap;
}

.caption {
  margin-top: var(--space-2);
}
</style>
