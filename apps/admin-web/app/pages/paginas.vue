<script setup lang="ts">
import { Copyright, Info, Lock, ScrollText } from 'lucide-vue-next'
import { SAVE_SITE_PAGE, SITE_PAGES } from '~/graphql/operations'

/** Texts of the public pages, with how they will look. */
useHead({ title: 'Páginas do site — Mangytoons Admin' })
interface PageText { body: string, updatedAt: string | null }
const KEYS = ['ABOUT', 'TERMS', 'PRIVACY', 'COPYRIGHT'] as const
type Key = typeof KEYS[number]

const TABS: (UiTab & { value: Key })[] = [
  { value: 'ABOUT', label: 'Sobre', icon: Info },
  { value: 'TERMS', label: 'Termos de uso', icon: ScrollText },
  { value: 'PRIVACY', label: 'Privacidade', icon: Lock },
  { value: 'COPYRIGHT', label: 'Direitos autorais', icon: Copyright },
]
const NOTES: Record<Key, string> = {
  ABOUT: 'O botão “Explorar o catálogo” fica sempre no fim da página.',
  TERMS: 'Quem compra aceita a versão que estiver no ar, e as versões antigas ficam guardadas. Os títulos “Convivência”, “Denúncias”, “Assinatura”, “Moedas”, “Doações” e “Contato” recebem links de outras telas: se mudar um deles, o link abre o começo da página.',
  PRIVACY: 'O título “Anúncios” recebe um link do aviso de anúncios.',
  COPYRIGHT: 'O formulário do pedido de retirada fica sempre depois do texto.',
}
const api = useApi()
const { confirm } = useConfirm()
const tab = ref<string>('ABOUT')
const drafts = reactive<Record<Key, string>>({ ABOUT: '', TERMS: '', PRIVACY: '', COPYRIGHT: '' })
const saved = useAsync(async () => {
  const d = await api.request<Record<Key, PageText>>(SITE_PAGES)
  for (const k of KEYS) drafts[k] = d[k].body
  return d
})
const changed = (k: Key) => !!saved.data.value && drafts[k].trim() !== saved.data.value[k].body.trim()
const dirty = computed(() => KEYS.some(changed))
const busy = ref(false)
const errors = reactive<Partial<Record<Key, string>>>({})

async function send(k: Key, body: string | null, done: string) {
  busy.value = true
  try {
    const { saveSitePage: p } = await api.request<{ saveSitePage: PageText }>(SAVE_SITE_PAGE, { p: k, b: body })
    saved.data.value = { ...saved.data.value!, [k]: p }
    drafts[k] = p.body
    useToast().ok(done)
  }
  catch (e) {
    useToast().error(e)
  }
  busy.value = false
}
async function save(k: Key) {
  errors[k] = drafts[k].trim() ? '' : 'Escreva o texto da página.'
  if (!errors[k]) await send(k, drafts[k], 'Página publicada.')
}
async function restore(k: Key) {
  if (!await confirm({
    title: 'Voltar ao texto original?',
    message: 'A página volta ao texto que veio com o site, e o que você escreveu sai do ar.',
    confirmLabel: 'Voltar ao original',
    danger: true,
  })) return
  errors[k] = ''
  await send(k, null, 'O texto original voltou.')
}

onBeforeRouteLeave(() => !dirty.value || confirm({
  title: 'Descartar alterações?',
  message: 'Há textos que ainda não foram publicados.',
  confirmLabel: 'Descartar',
  danger: true,
}))
function onBeforeUnload(e: BeforeUnloadEvent) {
  if (dirty.value) e.preventDefault()
}
onMounted(() => window.addEventListener('beforeunload', onBeforeUnload))
onBeforeUnmount(() => window.removeEventListener('beforeunload', onBeforeUnload))
</script>

<template>
  <div>
    <h1>Páginas do site</h1>
    <StateBlock
      :pending="saved.pending.value && !saved.data.value"
      :error="saved.data.value ? null : saved.error.value"
      @retry="saved.refresh"
    >
      <UiTabs
        v-if="saved.data.value"
        v-model="tab"
        :tabs="TABS"
        label="Páginas"
      >
        <template
          v-for="t in TABS"
          :key="t.value"
          #[t.value]
        >
          <div class="columns">
            <form
              novalidate
              @submit.prevent="save(t.value)"
            >
              <p class="muted">
                {{ saved.data.value[t.value].updatedAt ? `Publicada em ${formatDateTime(saved.data.value[t.value].updatedAt)}.` : 'Texto original do site.' }}
                {{ NOTES[t.value] }}
              </p>
              <UiField
                :label="`Texto de “${t.label}”`"
                :error="errors[t.value]"
              >
                <UiTextarea
                  v-model="drafts[t.value]"
                  rows="24"
                  maxlength="60000"
                />
              </UiField>
              <div class="actions">
                <UiButton
                  type="submit"
                  variant="primary"
                  :loading="busy"
                  :disabled="!changed(t.value)"
                >
                  Publicar
                </UiButton>
                <UiButton
                  v-if="changed(t.value)"
                  @click="drafts[t.value] = saved.data.value[t.value].body"
                >
                  Desfazer alterações
                </UiButton>
                <UiButton
                  v-if="saved.data.value[t.value].updatedAt"
                  :disabled="busy"
                  @click="restore(t.value)"
                >
                  Voltar ao original
                </UiButton>
              </div>
              <details>
                <summary>Como formatar</summary>
                <dl>
                  <dt><code>## Título</code></dt>
                  <dd>título de uma parte (<code>###</code> para um menor)</dd>
                  <dt><code>- item</code> ou <code>1. item</code></dt>
                  <dd>lista com marcadores ou com números</dd>
                  <dt><code>**texto**</code></dt>
                  <dd>negrito</dd>
                  <dt><code>[texto](/termos#moedas)</code></dt>
                  <dd>link para uma página do site, outro site (<code>https://</code>) ou e-mail (<code>mailto:</code>)</dd>
                  <dt><code>{contato}</code></dt>
                  <dd>sozinho na linha, mostra os dados preenchidos em Vendas e doações, na aba Configuração</dd>
                  <dt><code>{vendas}</code> … <code>{fim}</code></dt>
                  <dd>as linhas entre as duas só aparecem com as assinaturas e moedas ligadas. Para as doações, use <code>{doacoes}</code>. A prévia mostra tudo.</dd>
                </dl>
                <p>Uma linha em branco separa os parágrafos.</p>
              </details>
            </form>
            <section :aria-label="`Prévia de ${t.label}`">
              <h2>Prévia</h2>
              <!-- its links belong to the site, not to the panel -->
              <div
                class="card"
                inert
              >
                <UiRichText :source="textParts(drafts[t.value], { vendas: true, doacoes: true })">
                  <template #contact>
                    <p class="muted">
                      [Contato do site]
                    </p>
                  </template>
                </UiRichText>
              </div>
            </section>
          </div>
        </template>
      </UiTabs>
    </StateBlock>
  </div>
</template>

<style scoped>
.columns {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(24rem, 100%), 1fr));
  gap: var(--space-6);
  align-items: start;
}

form {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-4);
}

form p,
form :deep(.field) {
  margin: 0;
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}

section h2 {
  margin: 0 0 var(--space-3);
  font-size: var(--text-lg);
}

summary {
  cursor: pointer;
  font-weight: var(--weight-semibold);
}

dt {
  margin-top: var(--space-2);
}

dd {
  margin: 0;
  color: var(--muted);
}

code {
  overflow-wrap: anywhere;
}
</style>
