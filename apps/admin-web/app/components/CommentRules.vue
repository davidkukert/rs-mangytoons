<script setup lang="ts">
import { X } from 'lucide-vue-next'
import { ADD_BANNED_WORD, COMMENT_SETTINGS, REMOVE_BANNED_WORD, SET_COMMENTS_ENABLED, SET_PUBLIC_LISTS, UNSUSPEND_COMMENTER } from '~/graphql/operations'
import type { CommentSettings } from '~/utils/comments'

/** Comments and public lists on or off in the site, banned words and who is suspended. */
const api = useApi()
const { confirm } = useConfirm()
const state = useAsync(() => api.request<{ commentSettings: CommentSettings, publicListsEnabled: boolean }>(COMMENT_SETTINGS))
const s = computed(() => state.data.value?.commentSettings)
const lists = computed(() => state.data.value?.publicListsEnabled)

async function toggleSite() {
  const on = !s.value!.enabled
  if (!on && !await confirm({ title: 'Desligar os comentários do site?', message: 'Eles somem de todos os capítulos e ninguém comenta. Nada é apagado: tudo volta quando você ligar de novo.', confirmLabel: 'Desligar', danger: true })) return
  if (await withFeedback(() => api.request(SET_COMMENTS_ENABLED, { w: null, e: on }), on ? 'Comentários ligados.' : 'Comentários desligados.')) await state.refresh()
}

async function enableWork(id: string) {
  if (await withFeedback(() => api.request(SET_COMMENTS_ENABLED, { w: id, e: true }), 'Comentários da obra ligados.')) await state.refresh()
}

async function toggleLists() {
  const on = !lists.value
  if (!on && !await confirm({ title: 'Desligar as listas públicas do site?', message: 'As listas dos leitores passam a ser vistas só por quem as criou. Nada é apagado: tudo volta quando você ligar de novo.', confirmLabel: 'Desligar', danger: true })) return
  if (await withFeedback(() => api.request(SET_PUBLIC_LISTS, { e: on }), on ? 'Listas públicas ligadas.' : 'Listas públicas desligadas.')) await state.refresh()
}

const word = ref('')
const saving = ref(false)
async function addWord() {
  if (!word.value.trim()) return
  saving.value = true
  if (await withFeedback(() => api.request(ADD_BANNED_WORD, { w: word.value }), 'Palavra adicionada.')) {
    word.value = ''
    await state.refresh()
  }
  saving.value = false
}
async function removeWord(w: string) {
  if (await withFeedback(() => api.request(REMOVE_BANNED_WORD, { w }), 'Palavra removida.')) await state.refresh()
}
async function lift(u: string) {
  if (await withFeedback(() => api.request(UNSUSPEND_COMMENTER, { u }), 'A pessoa pode comentar de novo.')) await state.refresh()
}
</script>

<template>
  <StateBlock
    :pending="state.pending.value && !s"
    :error="s ? null : state.error.value"
    @retry="state.refresh"
  >
    <div
      v-if="s"
      class="rules"
    >
      <section class="card">
        <h2>Comentários no site</h2>
        <p>
          {{ s.enabled ? 'Ligados. Para desligar em uma obra só, use a fila de comentários ou os dados da obra.' : 'Desligados em todos os capítulos.' }}
        </p>
        <UiButton
          :variant="s.enabled ? 'secondary' : 'primary'"
          size="sm"
          @click="toggleSite"
        >
          {{ s.enabled ? 'Desligar comentários' : 'Ligar comentários' }}
        </UiButton>
        <template v-if="s.disabledWorks.length">
          <h3>Desligados nestas obras</h3>
          <ul
            class="people"
            aria-label="Obras sem comentários"
          >
            <li
              v-for="w in s.disabledWorks"
              :key="w.id"
            >
              <strong>{{ w.title }}</strong>
              <UiButton
                size="sm"
                :aria-label="`Religar comentários de ${w.title}`"
                @click="enableWork(w.id)"
              >
                Religar
              </UiButton>
            </li>
          </ul>
        </template>
      </section>

      <section class="card">
        <h2>Listas públicas dos leitores</h2>
        <p>
          {{ lists ? 'Ligadas: cada pessoa escolhe quais das suas listas publicar.' : 'Desligadas: só quem criou vê as próprias listas.' }}
        </p>
        <UiButton
          :variant="lists ? 'secondary' : 'primary'"
          size="sm"
          @click="toggleLists"
        >
          {{ lists ? 'Desligar listas públicas' : 'Ligar listas públicas' }}
        </UiButton>
      </section>

      <section class="card">
        <h2>Palavras proibidas</h2>
        <p>
          O comentário com uma delas é publicado, mas entra na fila para avaliação; a lista só é publicada depois de aprovada. Vale a palavra inteira ou a expressão, com ou sem acentos e maiúsculas, a partir de agora.
        </p>
        <form
          class="add"
          @submit.prevent="addWord"
        >
          <UiField label="Nova palavra ou expressão">
            <UiInput
              v-model="word"
              maxlength="60"
              autocomplete="off"
            />
          </UiField>
          <UiButton
            type="submit"
            :loading="saving"
          >
            Adicionar
          </UiButton>
        </form>
        <ul
          v-if="s.bannedWords.length"
          class="words"
          aria-label="Palavras proibidas"
        >
          <li
            v-for="w in s.bannedWords"
            :key="w"
          >
            {{ w }}
            <button
              class="btn btn-ghost btn-icon btn-sm"
              type="button"
              :aria-label="`Remover ${w}`"
              @click="removeWord(w)"
            >
              <X
                :size="14"
                aria-hidden="true"
              />
            </button>
          </li>
        </ul>
        <p
          v-else
          class="muted"
        >
          Nenhuma palavra na lista.
        </p>
      </section>

      <section class="card">
        <h2>Pessoas suspensas de comentar</h2>
        <ul
          v-if="s.suspensions.length"
          class="people"
          aria-label="Pessoas suspensas"
        >
          <li
            v-for="p in s.suspensions"
            :key="p.userId"
          >
            <div>
              <strong>{{ p.displayName }}</strong> <span class="muted">@{{ p.username }}</span>
              <p class="muted">
                {{ p.until ? `Até ${formatDateTime(p.until)}` : 'Até alguém liberar' }}{{ p.reason ? ` · ${p.reason}` : '' }}
              </p>
            </div>
            <UiButton
              size="sm"
              @click="lift(p.userId)"
            >
              Liberar<span class="sr-only"> {{ p.displayName }}</span>
            </UiButton>
          </li>
        </ul>
        <p
          v-else
          class="muted"
        >
          Ninguém está suspenso.
        </p>
      </section>
    </div>
  </StateBlock>
</template>

<style scoped>
.rules {
  display: grid;
  gap: var(--space-4);
  max-width: 56rem;
}

.card {
  display: grid;
  gap: var(--space-3);
  justify-items: start;
}

.card h2,
.card p {
  margin: 0;
}

.card h2 {
  font-size: var(--text-lg);
}

.add {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  gap: var(--space-2);
  width: 100%;
}

.add .field {
  flex: 1 1 12rem;
  max-width: 24rem;
  margin: 0;
}

.words {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  margin: 0;
  padding: 0;
  list-style: none;
}

.words li {
  display: inline-flex;
  align-items: center;
  padding-left: var(--space-3);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-full);
  overflow-wrap: anywhere;
}

.card h3 {
  margin: var(--space-3) 0 0;
  font-size: var(--text-base);
}

.people {
  width: 100%;
  margin: 0;
  padding: 0;
  list-style: none;
}

.people li {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  padding: var(--space-2) 0;
  overflow-wrap: anywhere;
}

.people .muted {
  font-size: var(--text-sm);
}
</style>
