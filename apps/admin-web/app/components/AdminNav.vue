<script setup lang="ts">
import type { NavGroup, NavItem } from '~/utils/navigation'

/** Sidebar links, grouped. Collapsed: icons only, the label in a tooltip (and for screen readers). */
defineProps<{
  sections: { group: NavGroup | null, items: NavItem[] }[]
  collapsed: boolean
  isActive: (to: string) => boolean
  /** what waits for someone, by route */
  counts?: Record<string, number>
}>()
</script>

<template>
  <nav
    class="admin-nav"
    :class="{ collapsed }"
    aria-label="Seções do painel"
  >
    <div
      v-for="s in sections"
      :key="s.group ?? 'top'"
      class="group"
    >
      <p
        v-if="s.group"
        :id="`nav-${s.group}`"
        class="group-title"
        :class="{ 'sr-only': collapsed }"
      >
        {{ s.group }}
      </p>
      <ul :aria-labelledby="s.group ? `nav-${s.group}` : undefined">
        <li
          v-for="item in s.items"
          :key="item.to"
        >
          <UiTooltip
            :content="item.label"
            side="right"
            :disabled="!collapsed"
          >
            <NuxtLink
              :to="item.to"
              class="link"
              :aria-current="isActive(item.to) ? 'page' : undefined"
            >
              <component
                :is="item.icon"
                :size="18"
                aria-hidden="true"
              />
              <span :class="{ 'sr-only': collapsed }">{{ item.label }}</span>
              <span
                v-if="counts?.[item.to]"
                class="count"
              >{{ counts[item.to]! > 99 ? '99+' : counts[item.to] }}<span class="sr-only"> pendentes</span></span>
            </NuxtLink>
          </UiTooltip>
        </li>
      </ul>
    </div>
  </nav>
</template>

<style scoped>
.admin-nav {
  display: grid;
  gap: var(--space-4);
}

.group-title {
  margin: 0 0 var(--space-1);
  padding: 0 var(--space-3);
  font-size: var(--text-xs);
  font-weight: var(--weight-semibold);
  letter-spacing: var(--tracking-wide);
  text-transform: uppercase;
  opacity: 0.7;
}

ul {
  display: grid;
  gap: var(--space-0-5);
  margin: 0;
  padding: 0;
  list-style: none;
}

.link {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  min-height: var(--control-h);
  padding: 0 var(--space-3);
  border-radius: var(--radius-md);
  color: inherit;
  font-size: var(--text-sm);
  font-weight: var(--weight-medium);
  text-decoration: none;
}

.count {
  min-width: var(--space-5);
  margin-left: auto;
  padding: 0 var(--space-1-5);
  border-radius: var(--radius-full);
  background: var(--accent);
  color: var(--accent-fg);
  font-size: var(--text-xs);
  font-weight: var(--weight-bold);
  line-height: var(--space-5);
  text-align: center;
}

.collapsed .count {
  position: absolute;
  top: 0;
  right: 0;
}

.collapsed .link {
  position: relative;
  justify-content: center;
  padding: 0;
}

.link[aria-current='page'] {
  background: var(--sidebar-active);
  color: var(--sidebar-active-fg);
  font-weight: var(--weight-semibold);
}

.link:hover {
  background: var(--sidebar-hover);
}
</style>
