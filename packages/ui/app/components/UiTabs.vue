<script setup lang="ts">
import { TabsContent, TabsIndicator, TabsList, TabsRoot, TabsTrigger } from 'reka-ui'

/**
 * Tabs (arrow keys move between tabs). Content goes in a slot named after
 * each tab value: <template #dados>...</template>.
 */
const model = defineModel<string>()
const props = defineProps<{
  tabs: UiTab[]
  /** accessible name of the tab list */
  label: string
}>()

// narrow screens: the open tab may be out of the strip (also when the counts arrive)
const list = useTemplateRef<{ $el: HTMLElement }>('list')
function reveal() {
  const strip = list.value?.$el
  revealInStrip(strip, strip?.querySelector<HTMLElement>('[role=tab][data-state=active]'))
}
onMounted(reveal)
watch([model, () => props.tabs], () => nextTick(reveal))
</script>

<template>
  <TabsRoot
    v-model="model"
    class="ui-tabs"
    :default-value="tabs[0]?.value"
  >
    <TabsList
      ref="list"
      class="ui-tabs-list"
      :aria-label="label"
    >
      <TabsIndicator class="ui-tabs-indicator" />
      <TabsTrigger
        v-for="t in tabs"
        :key="t.value"
        :value="t.value"
        class="ui-tabs-trigger"
      >
        <component
          :is="t.icon"
          v-if="t.icon"
          :size="16"
          aria-hidden="true"
        />
        {{ t.label }}
        <span
          v-if="t.count !== undefined"
          class="badge"
        >{{ t.count }}</span>
      </TabsTrigger>
    </TabsList>
    <TabsContent
      v-for="t in tabs"
      :key="t.value"
      :value="t.value"
      class="ui-tabs-content"
    >
      <slot :name="t.value" />
    </TabsContent>
  </TabsRoot>
</template>

<style>
.ui-tabs-list {
  position: relative;
  display: flex;
  gap: var(--space-1);
  border-bottom: var(--border-width) solid var(--border);
  overflow-x: auto;
  scrollbar-width: none;
}

.ui-tabs-trigger {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  min-height: var(--control-h);
  padding: 0 var(--space-3);
  border: 0;
  background: none;
  color: var(--muted);
  font: inherit;
  font-weight: var(--weight-semibold);
  white-space: nowrap;
  cursor: pointer;
  transition: color var(--duration-fast) var(--ease-out);
}

.ui-tabs-trigger:hover {
  color: var(--fg);
}

.ui-tabs-trigger[data-state='active'] {
  color: var(--accent-text);
}

.ui-tabs-trigger:focus-visible {
  outline-offset: -3px;
}

.ui-tabs-indicator {
  position: absolute;
  bottom: 0;
  left: 0;
  width: var(--reka-tabs-indicator-size);
  height: 3px;
  border-radius: var(--radius-full) var(--radius-full) 0 0;
  background: var(--accent);
  transform: translateX(var(--reka-tabs-indicator-position));
  transition:
    width var(--duration-base) var(--ease-out),
    transform var(--duration-base) var(--ease-out);
}

.ui-tabs-content {
  padding-top: var(--space-5);
}

.ui-tabs-content:focus-visible {
  outline-offset: 4px;
}
</style>
