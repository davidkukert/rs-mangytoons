<script setup lang="ts">
import { Bell } from 'lucide-vue-next'
import type { NotificationGroup } from '~/utils/notifications'

/**
 * Header button with the number of unread notices and a panel with the recent
 * ones. The number is refreshed when the header appears, when the tab becomes
 * visible again and every two minutes while it is visible.
 */
const REFRESH_EVERY = 120_000
const SHOWN = 6

const { count, refresh } = useUnreadNotifications()
const feed = useNotificationFeed(30)
const { list, marking, markAll } = feed
const open = ref(false)
const recent = computed(() => feed.days.value.flatMap(d => d.groups).slice(0, SHOWN))
const label = computed(() => (count.value ? `Notificações, ${count.value} não ${count.value === 1 ? 'lida' : 'lidas'}` : 'Notificações'))

watch(open, (now) => {
  if (now) void list.refresh()
})

function follow(group: NotificationGroup) {
  void feed.markGroup(group)
  open.value = false
}

let timer: ReturnType<typeof setInterval> | undefined
function refreshIfVisible() {
  if (document.visibilityState === 'visible') void refresh()
}
onMounted(() => {
  void refresh()
  timer = setInterval(refreshIfVisible, REFRESH_EVERY)
  document.addEventListener('visibilitychange', refreshIfVisible)
})
onBeforeUnmount(() => {
  clearInterval(timer)
  document.removeEventListener('visibilitychange', refreshIfVisible)
})
</script>

<template>
  <UiPopover v-model:open="open">
    <template #trigger>
      <button
        type="button"
        class="btn btn-ghost btn-icon bell"
        :aria-label="label"
      >
        <Bell
          :size="20"
          aria-hidden="true"
        />
        <span
          v-if="count"
          class="count"
          aria-hidden="true"
        >{{ count > 99 ? '99+' : count }}</span>
      </button>
    </template>

    <div class="head">
      <h2>Notificações</h2>
      <UiButton
        v-if="count"
        size="sm"
        variant="ghost"
        :loading="marking"
        @click="markAll"
      >
        Marcar tudo como lido
      </UiButton>
    </div>
    <div
      v-if="list.pending.value && !recent.length"
      class="loading"
      aria-hidden="true"
    >
      <UiSkeleton
        v-for="n in 3"
        :key="n"
        height="4rem"
      />
    </div>
    <div
      v-else-if="list.error.value && !recent.length"
      class="failed"
      role="alert"
    >
      <p>{{ errorMessage(list.error.value) }}</p>
      <UiButton
        size="sm"
        @click="list.refresh"
      >
        Tentar novamente
      </UiButton>
    </div>
    <NotificationList
      v-else-if="recent.length"
      :groups="recent"
      @follow="follow"
    />
    <UiEmptyState
      v-else
      compact
      :icon="Bell"
      title="Nenhuma novidade"
      description="Capítulos novos das obras que você está lendo ou favoritou aparecem aqui."
    />
    <div class="foot">
      <NuxtLink
        to="/notificacoes"
        class="btn btn-ghost btn-sm"
        @click="open = false"
      >
        Ver todas
      </NuxtLink>
    </div>
  </UiPopover>
</template>

<style scoped>
.bell {
  position: relative;
}

.count {
  position: absolute;
  top: 0;
  right: 0;
  min-width: var(--space-5);
  padding: 0 var(--space-1);
  border-radius: var(--radius-full);
  background: var(--accent);
  color: var(--accent-fg);
  font-size: var(--text-2xs);
  font-weight: var(--weight-bold);
  line-height: var(--space-5);
  text-align: center;
}

.head,
.foot {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  min-height: var(--control-h-lg);
  padding: var(--space-1) var(--space-2) var(--space-1) var(--space-4);
  border-bottom: var(--border-width) solid var(--border);
}

.head h2 {
  margin: 0;
  font-size: var(--text-base);
}

.foot {
  justify-content: center;
  padding: var(--space-1) var(--space-2);
  border-top: var(--border-width) solid var(--border);
  border-bottom: 0;
}

.loading,
.failed {
  display: grid;
  gap: var(--space-2);
  padding: var(--space-4);
}

.failed {
  justify-items: start;
}

.failed p {
  margin: 0;
}
</style>
