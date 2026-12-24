<script setup lang="ts">
import { Coins, LockKeyhole } from 'lucide-vue-next'
import { ApiError } from '#web-core/graphql'
import { MY_BALANCE, UNLOCK_CHAPTER } from '~/graphql/operations'
import type { ReaderChapter } from '~/graphql/types'

/** In place of the pages of a paid chapter the reader can't read. */
const props = defineProps<{ chapter: ReaderChapter }>()
const emit = defineEmits<{ open: [] }>()
const api = useApi()
const toast = useUiToast()
const { signedIn } = useSession()
/** The rules of the store: the app sells nothing and doesn't say where to buy. */
const inApp = isApp()
const when = computed(() => props.chapter.freeAt && new Date(props.chapter.freeAt).toLocaleString('pt-BR', { day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' }))

// ----- opening it with coins ------------------------------------------------------
const price = computed(() => props.chapter.coins)
const wallet = useAsync(async () => (signedIn.value && price.value ? (await api.request<{ myCoins: { balance: { total: number } } }>(MY_BALANCE)).myCoins.balance.total : null), { watch: [signedIn] })
const balance = computed(() => wallet.data.value ?? null)
const enough = computed(() => balance.value !== null && price.value !== null && balance.value >= price.value)
const asking = ref(false)
const opening = ref(false)
async function unlock() {
  if (opening.value) return
  opening.value = true
  try {
    const { unlockChapter: r } = await api.request<{ unlockChapter: { balance: { total: number } } }>(UNLOCK_CHAPTER, { id: props.chapter.id, c: price.value })
    toast.push({ title: 'Capítulo liberado', description: `Seu saldo: ${coins(r.balance.total)}.`, tone: 'ok' })
    asking.value = false
    emit('open')
  }
  catch (e) {
    asking.value = false
    const changed = e instanceof ApiError && e.code === 'CONFLICT'
    toast.push(changed
      ? { title: 'O capítulo ou o seu saldo mudou', description: 'Nada foi gasto. Confira o preço e tente de novo.', tone: 'danger' }
      : { title: 'Não foi possível liberar', description: errorMessage(e), tone: 'danger' })
    // the price or the balance may be another one now
    if (changed) emit('open')
    void wallet.refresh()
  }
  finally {
    opening.value = false
  }
}
</script>

<template>
  <section class="locked">
    <LockKeyhole
      :size="40"
      aria-hidden="true"
    />
    <h1>{{ price ? 'Capítulo pago' : when ? 'Por enquanto, só para assinantes' : 'Só para assinantes' }}</h1>
    <p>
      <strong>{{ chapter.work?.title }}</strong> · {{ chapterLabel(chapter) }}
    </p>
    <p v-if="when">
      Este capítulo fica grátis para todos em <time :datetime="chapter.freeAt!">{{ when }}</time>.
    </p>
    <p v-else>
      Este capítulo não tem data para ficar grátis.
    </p>
    <template v-if="price">
      <p>
        Libere por <strong>{{ coins(price) }}</strong> e leia quando quiser, sem pagar de novo.
        <template v-if="!inApp">
          Assinantes leem sem gastar moedas.
        </template>
      </p>
      <p
        v-if="balance !== null"
        class="balance"
      >
        Seu saldo: {{ coins(balance) }}.
      </p>
    </template>
    <div class="actions">
      <UiButton
        v-if="price && enough"
        variant="primary"
        :icon="Coins"
        @click="asking = true"
      >
        Liberar por {{ coins(price) }}
      </UiButton>
      <UiButton
        v-else-if="price && signedIn && balance !== null && !inApp"
        variant="primary"
        :icon="Coins"
        to="/moedas"
      >
        Comprar moedas
      </UiButton>
      <UiButton
        v-if="!inApp"
        :variant="price && signedIn ? 'secondary' : 'primary'"
        to="/assinatura"
      >
        Ler agora como assinante
      </UiButton>
      <UiButton
        v-if="!signedIn"
        :to="{ path: '/entrar', query: { next: $route.fullPath } }"
      >
        {{ price ? 'Entrar na minha conta' : 'Já sou assinante' }}
      </UiButton>
      <UiButton
        v-if="chapter.work"
        variant="ghost"
        :to="`/obras/${chapter.work.slug}`"
      >
        Voltar para a obra
      </UiButton>
    </div>

    <UiDialog
      v-if="price"
      v-model:open="asking"
      title="Liberar este capítulo?"
      size="sm"
    >
      <p>
        {{ chapterLabel(chapter) }} de {{ chapter.work?.title }} por <strong>{{ coins(price) }}</strong>. Saldo depois: {{ coins((balance ?? 0) - price) }}.
      </p>
      <p>
        {{ when ? `Ele fica grátis para todos em ${when}.` : 'Ele não tem data para ficar grátis.' }}
      </p>
      <template #footer>
        <UiButton
          variant="ghost"
          @click="asking = false"
        >
          Agora não
        </UiButton>
        <UiButton
          variant="primary"
          :loading="opening"
          @click="unlock"
        >
          Liberar e ler
        </UiButton>
      </template>
    </UiDialog>
  </section>
</template>

<style scoped>
.locked {
  display: grid;
  gap: var(--space-4);
  justify-items: center;
  align-content: center;
  max-width: 36rem;
  min-height: 100vh;
  margin: 0 auto;
  padding: var(--space-6) var(--space-4);
  text-align: center;
}

.locked > svg {
  color: var(--accent);
}

h1,
p {
  margin: 0;
  overflow-wrap: anywhere;
}

.balance {
  color: var(--muted);
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  justify-content: center;
}
</style>
