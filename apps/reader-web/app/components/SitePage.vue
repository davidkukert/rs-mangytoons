<script setup lang="ts">
import { SITE_PAGE } from '~/graphql/operations'

/** A public page whose text is written in the panel. */
const props = defineProps<{ page: 'ABOUT' | 'TERMS' | 'PRIVACY' | 'COPYRIGHT', title: string, dated?: boolean }>()
useHead({ title: `${props.title} — Mangytoons` })
const api = useApi()
const route = useRoute()
const { parts, known } = useSiteParts()
const source = computed(() => textParts(text.data.value?.body ?? '', { vendas: parts.value.sales, doacoes: parts.value.donations }))
const text = useAsync(async () => (await api.request<{ sitePage: { body: string, updatedAt: string | null } }>(SITE_PAGE, { p: props.page }, { anonymous: true })).sitePage)

// the part asked in the address only exists after the text arrives
watch([text.data, known], async ([t]) => {
  if (!t || !route.hash) return
  await nextTick()
  document.getElementById(decodeURIComponent(route.hash.slice(1)))?.scrollIntoView()
})
</script>

<template>
  <article class="prose">
    <p class="eyebrow">
      Mangytoons
    </p>
    <h1>{{ title }}</h1>
    <slot name="instead">
      <StateBlock
        :pending="text.pending.value && !text.data.value"
        :error="text.data.value ? null : text.error.value"
        @retry="text.refresh"
      >
        <p
          v-if="dated && text.data.value?.updatedAt"
          class="muted"
        >
          Atualizada em {{ new Date(text.data.value.updatedAt).toLocaleDateString('pt-BR', { dateStyle: 'long' }) }}.
        </p>
        <UiRichText :source="source">
          <template #contact>
            <SellerContact />
          </template>
        </UiRichText>
      </StateBlock>
      <slot />
    </slot>
  </article>
</template>

<style scoped>
.prose {
  max-width: 42rem;
  margin-inline: auto;
}

.prose h1 {
  margin-top: var(--space-1);
  font-size: var(--text-4xl);
}
</style>
