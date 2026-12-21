<script setup lang="ts">
import { DialogClose, DialogContent, DialogDescription, DialogOverlay, DialogPortal, DialogRoot, DialogTitle, DialogTrigger } from 'reka-ui'
import { X } from 'lucide-vue-next'

/**
 * Modal dialog: traps focus, closes on Esc and on the close button, and
 * returns focus to the trigger. Use the `trigger` slot or v-model:open.
 */
const open = defineModel<boolean>('open', { default: false })
withDefaults(defineProps<{
  title: string
  description?: string
  size?: 'sm' | 'md' | 'lg'
  /** clicking outside does not close (forms with unsaved data) */
  persistent?: boolean
}>(), { size: 'md' })
</script>

<template>
  <DialogRoot v-model:open="open">
    <DialogTrigger
      v-if="$slots.trigger"
      as-child
    >
      <slot name="trigger" />
    </DialogTrigger>
    <DialogPortal>
      <DialogOverlay class="ui-overlay" />
      <DialogContent
        class="ui-dialog"
        :class="`size-${size}`"
        @pointer-down-outside="persistent && $event.preventDefault()"
        @interact-outside="persistent && $event.preventDefault()"
      >
        <header class="ui-dialog-header">
          <DialogTitle class="ui-dialog-title">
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
          class="ui-dialog-description"
        >
          {{ description }}
        </DialogDescription>
        <div class="ui-dialog-body">
          <slot />
        </div>
        <footer
          v-if="$slots.footer"
          class="ui-dialog-footer"
        >
          <slot name="footer" />
        </footer>
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>

<style>
.ui-overlay {
  position: fixed;
  inset: 0;
  z-index: var(--z-overlay);
  background: var(--overlay);
  animation: ui-fade-in var(--duration-base) var(--ease-out);
}

.ui-dialog {
  position: fixed;
  top: 50%;
  left: 50%;
  z-index: var(--z-modal);
  display: flex;
  flex-direction: column;
  width: min(32rem, 100% - 2 * var(--space-4));
  max-height: calc(100dvh - 2 * var(--space-8));
  padding: var(--space-6);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-xl);
  background: var(--surface);
  color: var(--fg);
  box-shadow: var(--shadow-lg);
  transform: translate(-50%, -50%);
  animation: ui-dialog-in var(--duration-base) var(--ease-out);
}

.ui-dialog:focus {
  outline: none;
}

.ui-dialog.size-sm {
  width: min(24rem, 100% - 2 * var(--space-4));
}

.ui-dialog.size-lg {
  width: min(48rem, 100% - 2 * var(--space-4));
}

.ui-dialog-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--space-4);
}

.ui-dialog-title {
  margin: 0;
  font-size: var(--text-xl);
}

.ui-dialog-description {
  margin: var(--space-2) 0 0;
  color: var(--muted);
}

.ui-dialog-body {
  margin-top: var(--space-4);
  overflow-y: auto;
}

.ui-dialog-footer {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: var(--space-2);
  margin-top: var(--space-6);
}

@keyframes ui-dialog-in {
  from {
    opacity: 0;
    transform: translate(-50%, -48%) scale(0.97);
  }

  to {
    opacity: 1;
    transform: translate(-50%, -50%);
  }
}
</style>
