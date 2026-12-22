<script setup lang="ts">
import { ToastClose, ToastDescription, ToastProvider, ToastRoot, ToastTitle, ToastViewport } from 'reka-ui'
import { CircleAlert, CircleCheck, Info, TriangleAlert, X } from 'lucide-vue-next'

/** Renders the useUiToast() queue. Mount once per app (e.g. in the layout). */
const { toasts, dismiss } = useUiToast()
const ICONS = { ok: CircleCheck, danger: CircleAlert, warn: TriangleAlert, info: Info }
</script>

<template>
  <ToastProvider
    label="Notificação"
    swipe-direction="right"
  >
    <ToastRoot
      v-for="t in toasts"
      :key="t.id"
      class="ui-toast"
      :class="`tone-${t.tone}`"
      :duration="t.duration"
      :type="t.tone === 'danger' ? 'foreground' : 'background'"
      @update:open="(open: boolean) => !open && dismiss(t.id)"
    >
      <component
        :is="t.icon ?? ICONS[t.tone]"
        class="ui-toast-icon"
        :size="20"
        aria-hidden="true"
      />
      <div class="ui-toast-text">
        <ToastTitle class="ui-toast-title">
          {{ t.title }}
        </ToastTitle>
        <ToastDescription
          v-if="t.description"
          class="ui-toast-description"
        >
          {{ t.description }}
        </ToastDescription>
      </div>
      <ToastClose
        class="btn btn-ghost btn-icon btn-sm"
        aria-label="Fechar notificação"
      >
        <X
          :size="16"
          aria-hidden="true"
        />
      </ToastClose>
    </ToastRoot>
    <ToastViewport
      label="Avisos ({hotkey})"
      class="ui-toast-viewport"
    />
  </ToastProvider>
</template>

<style>
.ui-toast-viewport {
  position: fixed;
  right: 0;
  bottom: 0;
  z-index: var(--z-toast);
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  width: min(24rem, 100%);
  margin: 0;
  padding: var(--space-4);
  list-style: none;
  outline: none;
}

.ui-toast {
  display: flex;
  align-items: flex-start;
  gap: var(--space-3);
  padding: var(--space-3) var(--space-3) var(--space-3) var(--space-4);
  border: var(--border-width) solid var(--border);
  border-left: 4px solid var(--toast-color);
  border-radius: var(--radius-lg);
  background: var(--surface);
  color: var(--fg);
  box-shadow: var(--shadow-lg);
  animation: ui-pop-in var(--duration-base) var(--ease-out);
}

.ui-toast.tone-ok {
  --toast-color: var(--ok);
}

.ui-toast.tone-danger {
  --toast-color: var(--danger);
}

.ui-toast.tone-warn {
  --toast-color: var(--warn);
}

.ui-toast.tone-info {
  --toast-color: var(--info);
}

.ui-toast-icon {
  flex: none;
  margin-top: var(--space-0-5);
  color: var(--toast-color);
}

.ui-toast-text {
  flex: 1;
  min-width: 0;
}

.ui-toast-title {
  font-weight: var(--weight-semibold);
}

.ui-toast-description {
  margin-top: var(--space-0-5);
  color: var(--muted);
  font-size: var(--text-sm);
}

.ui-toast[data-swipe='move'] {
  transform: translateX(var(--reka-toast-swipe-move-x));
}

.ui-toast[data-swipe='end'] {
  animation: ui-toast-out var(--duration-base) var(--ease-out) forwards;
}

@keyframes ui-toast-out {
  to {
    opacity: 0;
    transform: translateX(100%);
  }
}
</style>
