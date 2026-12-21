<script setup lang="ts">
import { DialogClose, DialogContent, DialogDescription, DialogOverlay, DialogPortal, DialogRoot, DialogTitle, DialogTrigger } from 'reka-ui'
import { X } from 'lucide-vue-next'

/**
 * Side or bottom sheet (filters on mobile, settings panels, navigation).
 * Same behavior as UiDialog: focus trap, Esc, focus return.
 */
const open = defineModel<boolean>('open', { default: false })
withDefaults(defineProps<{
  title: string
  description?: string
  side?: 'left' | 'right' | 'bottom'
  /**
   * `false`: no dimmed overlay and no focus trap, so the page behind stays
   * visible and usable (e.g. settings with a live preview). Esc still closes.
   */
  modal?: boolean
}>(), { side: 'right', modal: true })
</script>

<template>
  <DialogRoot
    v-model:open="open"
    :modal="modal"
  >
    <DialogTrigger
      v-if="$slots.trigger"
      as-child
    >
      <slot name="trigger" />
    </DialogTrigger>
    <DialogPortal>
      <DialogOverlay
        v-if="modal"
        class="ui-overlay"
      />
      <DialogContent
        class="ui-drawer"
        :class="`side-${side}`"
      >
        <header class="ui-drawer-header">
          <DialogTitle class="ui-drawer-title">
            {{ title }}
          </DialogTitle>
          <DialogClose
            class="btn btn-ghost btn-icon btn-sm"
            aria-label="Fechar"
          >
            <X
              :size="18"
              aria-hidden="true"
            />
          </DialogClose>
        </header>
        <DialogDescription
          v-if="description"
          class="ui-drawer-description"
        >
          {{ description }}
        </DialogDescription>
        <div class="ui-drawer-body">
          <slot />
        </div>
        <footer
          v-if="$slots.footer"
          class="ui-drawer-footer"
        >
          <slot name="footer" />
        </footer>
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>

<style>
.ui-drawer {
  position: fixed;
  z-index: var(--z-modal);
  display: flex;
  flex-direction: column;
  background: var(--surface);
  color: var(--fg);
  box-shadow: var(--shadow-lg);
}

.ui-drawer:focus {
  outline: none;
}

.ui-drawer.side-right,
.ui-drawer.side-left {
  top: 0;
  bottom: 0;
  width: min(24rem, 100% - var(--space-12));
}

.ui-drawer.side-right {
  right: 0;
  border-left: var(--border-width) solid var(--border);
  animation: ui-drawer-right var(--duration-slow) var(--ease-out);
}

.ui-drawer.side-left {
  left: 0;
  border-right: var(--border-width) solid var(--border);
  animation: ui-drawer-left var(--duration-slow) var(--ease-out);
}

.ui-drawer.side-bottom {
  left: 0;
  right: 0;
  bottom: 0;
  max-height: 85dvh;
  border-top: var(--border-width) solid var(--border);
  border-radius: var(--radius-xl) var(--radius-xl) 0 0;
  padding-bottom: env(safe-area-inset-bottom);
  animation: ui-drawer-bottom var(--duration-slow) var(--ease-out);
}

.ui-drawer-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-4);
  padding: var(--space-4) var(--space-5);
  border-bottom: var(--border-width) solid var(--border);
}

.ui-drawer-title {
  margin: 0;
  font-size: var(--text-lg);
}

.ui-drawer-description {
  margin: var(--space-3) var(--space-5) 0;
  color: var(--muted);
}

.ui-drawer-body {
  flex: 1;
  padding: var(--space-5);
  overflow-y: auto;
}

.ui-drawer-footer {
  display: flex;
  gap: var(--space-2);
  justify-content: flex-end;
  padding: var(--space-4) var(--space-5);
  border-top: var(--border-width) solid var(--border);
}

@keyframes ui-drawer-right {
  from {
    transform: translateX(100%);
  }
}

@keyframes ui-drawer-left {
  from {
    transform: translateX(-100%);
  }
}

@keyframes ui-drawer-bottom {
  from {
    transform: translateY(100%);
  }
}
</style>
