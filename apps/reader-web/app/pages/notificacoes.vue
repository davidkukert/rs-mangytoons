<script setup lang="ts">
import { Bell, CheckCheck } from 'lucide-vue-next'

definePageMeta({ middleware: 'auth' })
useHead({ title: 'Notificações — Mangytoons' })

const feed = useNotificationFeed(50)
const { items, days, hasMore, list, loadMore, loadingMore, markGroup, markAll, marking, unreadCount } = feed
void list.refresh()
</script>

<template>
  <div class="page">
    <header class="page-head">
      <div>
        <h1>Notificações</h1>
        <p class="muted">
          Capítulos novos das obras que você está lendo ou favoritou, problemas que você relatou e foram resolvidos, respostas aos seus comentários, listas de quem você segue e decisões da moderação, dos últimos 90 dias.
        </p>
      </div>
      <UiButton
        v-if="unreadCount"
        :icon="CheckCheck"
        :loading="marking"
        @click="markAll"
      >
        Marcar tudo como lido
      </UiButton>
    </header>

    <div
      v-if="list.pending.value && !items.length"
      class="skeleton"
      aria-hidden="true"
    >
      <UiSkeleton
        v-for="n in 6"
        :key="n"
        height="5rem"
      />
    </div>
    <StateBlock
      v-else
      :pending="false"
      :error="list.error.value"
      @retry="list.refresh"
    >
      <UiEmptyState
        v-if="!days.length"
        :icon="Bell"
        title="Nenhuma novidade por enquanto"
        description="Marque uma obra como “Lendo” ou favorite-a para saber quando sair um capítulo novo."
      >
        <UiButton
          to="/catalogo"
          variant="primary"
        >
          Explorar o catálogo
        </UiButton>
      </UiEmptyState>
      <div
        v-else
        class="days"
      >
        <section
          v-for="(d, n) in days"
          :key="d.label"
          :aria-labelledby="`dia-${n}`"
        >
          <h2
            :id="`dia-${n}`"
            class="day"
          >
            {{ d.label }}
          </h2>
          <NotificationList
            class="box"
            :groups="d.groups"
            @follow="markGroup"
          />
        </section>
      </div>
      <div
        v-if="hasMore"
        class="more"
      >
        <UiButton
          :loading="loadingMore"
          @click="loadMore"
        >
          Carregar mais
        </UiButton>
      </div>
    </StateBlock>
  </div>
</template>

<style scoped>
.page {
  display: grid;
  gap: var(--space-5);
  max-width: 48rem;
}

.page-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
}

.page-head > div {
  flex: 1 1 18rem;
}

.page-head h1,
.page-head p {
  margin: 0;
}

.skeleton {
  display: grid;
  gap: var(--space-2);
}

.days {
  display: grid;
  gap: var(--space-6);
}

.day {
  margin: 0 0 var(--space-2);
  color: var(--muted);
  font-size: var(--text-sm);
  font-weight: var(--weight-semibold);
  letter-spacing: var(--tracking-wide);
  text-transform: uppercase;
}

.box {
  overflow: hidden;
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface);
}

.more {
  display: grid;
  justify-items: center;
  margin-top: var(--space-6);
}
</style>
