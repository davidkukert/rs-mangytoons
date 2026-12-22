<script setup lang="ts">
import { BookOpen, Heart, LogOut, Pencil, Plus, Search, Settings, Share2, SlidersHorizontal, Trash2, User } from 'lucide-vue-next'

/**
 * Design system gallery (/_ui). Development and visual-test builds only.
 * ?tema=light|dark|sepia forces a theme; without it the OS preference wins.
 */
// standalone page: no app layout, and the admin's access middleware lets it through
definePageMeta({ layout: false, public: true })
useHead({ title: 'Design system — Mangytoons', meta: [{ name: 'robots', content: 'noindex' }] })

const route = useRoute()
const THEMES = [
  { value: 'system', label: 'Sistema' },
  { value: 'light', label: 'Claro' },
  { value: 'dark', label: 'Escuro' },
  { value: 'sepia', label: 'Sépia' },
] as const
type GalleryTheme = typeof THEMES[number]['value']
const theme = ref<GalleryTheme>((THEMES.some(t => t.value === route.query.tema) ? route.query.tema : 'system') as GalleryTheme)
watchEffect(() => {
  const root = document.documentElement
  if (theme.value === 'system') delete root.dataset.theme
  else root.dataset.theme = theme.value
})

const COLORS = [
  'bg', 'surface', 'surface-2', 'surface-3', 'fg', 'muted', 'subtle', 'border', 'border-strong',
  'accent', 'accent-hover', 'accent-text', 'accent-soft', 'danger', 'danger-solid', 'danger-soft', 'ok', 'ok-soft', 'warn', 'warn-soft', 'info', 'info-soft', 'focus',
]
const TYPE_SCALE = ['5xl', '4xl', '3xl', '2xl', 'xl', 'lg', 'base', 'sm', 'xs']

const name = ref('Café na Lua')
const email = ref('leitor@')
const bio = ref('')
const kind = ref<string | null>('MANGA')
const KINDS: UiOption[] = [
  { value: 'MANGA', label: 'Mangá' },
  { value: 'MANHWA', label: 'Manhwa' },
  { value: 'MANHUA', label: 'Manhua' },
]
const genres = ref(new Set(['Ação']))
function toggleGenre(g: string) {
  const next = new Set(genres.value)
  if (next.has(g)) next.delete(g)
  else next.add(g)
  genres.value = next
}
const filters = ref(['Mangá', 'Em andamento'])
const GENRES = [
  { id: 'g1', name: 'Ação' },
  { id: 'g2', name: 'Aventura' },
  { id: 'g3', name: 'Comédia' },
  { id: 'g4', name: 'Fantasia' },
  { id: 'g5', name: 'Romance' },
]
const pickedGenres = ref(['g1', 'g4'])
const tab = ref('dados')
const dialogOpen = ref(false)
const drawerOpen = ref(false)
const toast = useUiToast()
const TABLE_COLUMNS: UiColumn[] = [
  { key: 'title', label: 'Obra', sortable: true },
  { key: 'status', label: 'Situação' },
  { key: 'views', label: 'Leituras', sortable: true, sortDir: 'desc', align: 'end' },
]
const tableRows = [
  { id: '1', title: 'Jardim de Neon', status: 'Publicada', views: '3.410' },
  { id: '2', title: 'Café na Lua', status: 'Publicada', views: '1.902' },
  { id: '3', title: 'Rascunho Sem Título', status: 'Rascunho', views: '0' },
]
const tableSort = ref<UiSort | null>({ key: 'views', dir: 'desc' })
const tableSelected = ref<string[]>(['2'])
const tableDensity = ref<UiDensity>('comfortable')
const menuItems: UiMenuEntry[] = [
  { label: 'Perfil', icon: User },
  { label: 'Configurações', icon: Settings },
  { label: 'Sair', icon: LogOut, danger: true, separated: true },
]
</script>

<template>
  <main class="gallery">
    <header class="gallery-head">
      <div>
        <p class="eyebrow">
          Mangytoons
        </p>
        <h1>Design system</h1>
        <p class="muted">
          Tokens e componentes compartilhados por leitor e painel (<code>packages/ui</code>).
        </p>
      </div>
      <div
        class="cluster"
        role="group"
        aria-label="Tema"
      >
        <UiChip
          v-for="t in THEMES"
          :key="t.value"
          :pressed="theme === t.value"
          @click="theme = t.value"
        >
          {{ t.label }}
        </UiChip>
      </div>
    </header>

    <section
      class="gallery-section"
      aria-labelledby="g-cores"
    >
      <h2 id="g-cores">
        Cores
      </h2>
      <ul class="swatches">
        <li
          v-for="c in COLORS"
          :key="c"
        >
          <span
            class="swatch"
            :style="{ background: `var(--${c})` }"
          />
          <code>--{{ c }}</code>
        </li>
      </ul>
    </section>

    <section
      class="gallery-section"
      aria-labelledby="g-tipo"
    >
      <h2 id="g-tipo">
        Tipografia
      </h2>
      <p
        v-for="s in TYPE_SCALE"
        :key="s"
        class="type-row"
        :class="{ display: ['5xl', '4xl', '3xl', '2xl'].includes(s) }"
        :style="{ fontSize: `var(--text-${s})` }"
      >
        <code class="type-label">{{ s }}</code> A barista do café da base lunar
      </p>
    </section>

    <section
      class="gallery-section"
      aria-labelledby="g-botoes"
    >
      <h2 id="g-botoes">
        Botões
      </h2>
      <div class="cluster">
        <UiButton
          variant="primary"
          :icon="BookOpen"
        >
          Começar a ler
        </UiButton>
        <UiButton :icon="Heart">
          Favoritar
        </UiButton>
        <UiButton variant="ghost">
          Cancelar
        </UiButton>
        <UiButton
          variant="danger"
          :icon="Trash2"
        >
          Excluir
        </UiButton>
        <UiButton variant="danger-solid">
          Excluir definitivamente
        </UiButton>
        <UiButton variant="link">
          Ver todos
        </UiButton>
      </div>
      <div class="cluster">
        <UiButton
          variant="primary"
          size="sm"
        >
          Pequeno
        </UiButton>
        <UiButton variant="primary">
          Médio
        </UiButton>
        <UiButton
          variant="primary"
          size="lg"
        >
          Grande
        </UiButton>
        <UiButton
          variant="primary"
          loading
        >
          Salvando
        </UiButton>
        <UiButton disabled>
          Desabilitado
        </UiButton>
      </div>
      <div class="cluster">
        <UiIconButton
          :icon="Search"
          label="Buscar"
        />
        <UiIconButton
          :icon="Heart"
          label="Favorito"
          :pressed="true"
        />
        <UiIconButton
          :icon="Share2"
          label="Compartilhar"
          variant="secondary"
        />
        <UiIconButton
          :icon="Plus"
          label="Nova obra"
          variant="primary"
        />
        <UiIconButton
          :icon="Pencil"
          label="Editar"
          size="sm"
          variant="secondary"
        />
      </div>
    </section>

    <section
      class="gallery-section"
      aria-labelledby="g-campos"
    >
      <h2 id="g-campos">
        Campos
      </h2>
      <div class="form-grid">
        <UiField
          label="Título"
          hint="Como aparece no catálogo."
          required
        >
          <UiInput v-model="name" />
        </UiField>
        <UiField
          label="E-mail"
          error="Informe um e-mail válido."
        >
          <UiInput
            v-model="email"
            type="email"
          />
        </UiField>
        <UiField label="Buscar">
          <UiInput
            placeholder="Ex.: dragão"
            :icon="Search"
            type="search"
          />
        </UiField>
        <UiField label="Tipo">
          <UiSelect
            v-model="kind"
            :options="KINDS"
          />
        </UiField>
        <UiField
          label="Sinopse"
          class="span-2"
        >
          <UiTextarea
            v-model="bio"
            placeholder="Conte a história em poucas linhas."
          />
        </UiField>
        <UiField label="Desabilitado">
          <UiInput
            model-value="Somente leitura"
            disabled
          />
        </UiField>
      </div>
    </section>

    <section
      class="gallery-section"
      aria-labelledby="g-multi"
    >
      <h2 id="g-multi">
        Seleção múltipla
      </h2>
      <div class="gallery-narrow">
        <UiMultiCombobox
          id="g-generos"
          v-model="pickedGenres"
          label="Gêneros"
          noun="gênero"
          :options="GENRES"
          hint="Digite para filtrar; Enter marca ou desmarca."
          creatable
        />
      </div>
    </section>

    <section
      class="gallery-section"
      aria-labelledby="g-selos"
    >
      <h2 id="g-selos">
        Selos e chips
      </h2>
      <div class="cluster">
        <UiBadge>Rascunho</UiBadge>
        <UiBadge tone="accent">
          Manhwa
        </UiBadge>
        <UiBadge tone="solid">
          Novo
        </UiBadge>
        <UiBadge tone="ok">
          Publicada
        </UiBadge>
        <UiBadge tone="warn">
          Em hiato
        </UiBadge>
        <UiBadge tone="danger">
          Banido
        </UiBadge>
        <UiBadge tone="info">
          Em breve
        </UiBadge>
        <UiBadge
          tone="accent"
          outline
        >
          16+
        </UiBadge>
      </div>
      <div class="cluster">
        <UiChip
          v-for="g in ['Ação', 'Comédia', 'Fantasia', 'Romance']"
          :key="g"
          :pressed="genres.has(g)"
          :count="g === 'Ação' ? 12 : 4"
          @click="toggleGenre(g)"
        >
          {{ g }}
        </UiChip>
        <UiChip to="/_ui">
          #Culinária
        </UiChip>
      </div>
      <div class="cluster">
        <UiChip
          v-for="f in filters"
          :key="f"
          removable
          :remove-label="`Remover filtro ${f}`"
          @remove="filters = filters.filter(x => x !== f)"
        >
          {{ f }}
        </UiChip>
      </div>
    </section>

    <section
      class="gallery-section"
      aria-labelledby="g-superficies"
    >
      <h2 id="g-superficies">
        Superfícies
      </h2>
      <div class="cards">
        <UiCard>
          <template #header>
            <h3>Cartão</h3>
            <UiBadge tone="ok">
              Ativo
            </UiBadge>
          </template>
          <p class="muted">
            Conteúdo agrupado com borda suave e sombra pequena.
          </p>
          <template #footer>
            <UiButton size="sm">
              Cancelar
            </UiButton>
            <UiButton
              size="sm"
              variant="primary"
            >
              Salvar
            </UiButton>
          </template>
        </UiCard>
        <UiCard interactive>
          <h3>Interativo</h3>
          <p class="muted">
            Eleva no hover (cartões clicáveis).
          </p>
        </UiCard>
        <UiCard aria-busy="true">
          <UiSkeleton
            height="8rem"
            radius="md"
          />
          <UiSkeleton
            :lines="3"
            class="mt"
          />
        </UiCard>
      </div>
      <div
        class="alert alert-info"
        role="status"
      >
        Novos capítulos às sextas-feiras.
      </div>
      <div class="alert alert-ok">
        Alterações salvas.
      </div>
      <div class="alert alert-warn">
        A obra está em hiato.
      </div>
      <div
        class="alert alert-error"
        role="alert"
      >
        Não foi possível carregar o catálogo.
      </div>
      <UiCard padding="none">
        <UiEmptyState
          title="Sua biblioteca está vazia"
          description="Salve obras para acompanhar novos capítulos."
        >
          <UiButton
            variant="primary"
            :icon="Search"
          >
            Explorar catálogo
          </UiButton>
        </UiEmptyState>
      </UiCard>
    </section>

    <section
      class="gallery-section"
      aria-labelledby="g-tabela"
    >
      <h2 id="g-tabela">
        Tabela
      </h2>
      <UiDataTable
        v-model:sort="tableSort"
        v-model:selected="tableSelected"
        v-model:density="tableDensity"
        :columns="TABLE_COLUMNS"
        :rows="tableRows"
        :row-key="r => r.id"
        :select-label="r => `Selecionar ${r.title}`"
        label="Obras (exemplo)"
        selectable
      >
        <template #toolbar>
          {{ tableRows.length }} obras
        </template>
        <template #bulk="{ count, clear }">
          <strong>{{ count }} selecionada(s)</strong>
          <UiButton size="sm">
            Publicar
          </UiButton>
          <UiButton
            size="sm"
            variant="link"
            @click="clear"
          >
            Limpar seleção
          </UiButton>
        </template>
        <template #cell-title="{ row }">
          <a href="#g-tabela">{{ row.title }}</a>
        </template>
        <template #cell-status="{ row }">
          <UiBadge :tone="row.status === 'Publicada' ? 'ok' : 'neutral'">
            {{ row.status }}
          </UiBadge>
        </template>
        <template #footer>
          <span>Mostrando 3 de 3</span>
        </template>
      </UiDataTable>
      <UiDataTable
        :columns="TABLE_COLUMNS"
        :rows="[]"
        :row-key="r => r.id"
        :density-toggle="false"
        label="Tabela vazia (exemplo)"
        empty-title="Nenhuma obra encontrada"
        empty-description="Tente outro filtro."
      />
    </section>

    <section
      class="gallery-section"
      aria-labelledby="g-navegacao"
    >
      <h2 id="g-navegacao">
        Abas e sobreposições
      </h2>
      <UiTabs
        v-model="tab"
        label="Seções da obra"
        :tabs="[{ value: 'dados', label: 'Dados' }, { value: 'capitulos', label: 'Capítulos', count: 12 }, { value: 'historico', label: 'Histórico' }]"
      >
        <template #dados>
          <p>Informações gerais da obra.</p>
        </template>
        <template #capitulos>
          <p>Lista de capítulos.</p>
        </template>
        <template #historico>
          <p>Registro de alterações.</p>
        </template>
      </UiTabs>
      <div class="cluster">
        <UiDialog
          v-model:open="dialogOpen"
          title="Excluir obra?"
          description="A obra vai para a lixeira e pode ser restaurada em 30 dias."
          size="sm"
        >
          <template #trigger>
            <UiButton
              variant="danger"
              data-testid="open-dialog"
            >
              Abrir diálogo
            </UiButton>
          </template>
          <template #footer>
            <UiButton @click="dialogOpen = false">
              Cancelar
            </UiButton>
            <UiButton
              variant="danger-solid"
              @click="dialogOpen = false"
            >
              Excluir
            </UiButton>
          </template>
        </UiDialog>
        <UiDrawer
          v-model:open="drawerOpen"
          title="Filtros"
        >
          <template #trigger>
            <UiButton
              :icon="SlidersHorizontal"
              data-testid="open-drawer"
            >
              Abrir gaveta
            </UiButton>
          </template>
          <UiField label="Ordenar por">
            <UiSelect
              v-model="kind"
              :options="KINDS"
            />
          </UiField>
          <template #footer>
            <UiButton
              variant="primary"
              block
              @click="drawerOpen = false"
            >
              Aplicar
            </UiButton>
          </template>
        </UiDrawer>
        <UiMenu :items="menuItems">
          <template #trigger>
            <UiButton
              :icon="User"
              data-testid="open-menu"
            >
              Menu
            </UiButton>
          </template>
        </UiMenu>
        <UiTooltip content="Dica curta">
          <UiButton>Tooltip</UiButton>
        </UiTooltip>
        <UiButton
          data-testid="push-toast"
          @click="toast.success('Obra salva', 'As alterações já estão visíveis no leitor.')"
        >
          Toast
        </UiButton>
      </div>
    </section>
    <UiToastHost />
  </main>
</template>

<style scoped>
.gallery {
  width: min(var(--container-max), 100% - 2 * var(--container-gutter));
  margin-inline: auto;
  padding-block: var(--space-8) var(--space-16);
}

.gallery-head {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  justify-content: space-between;
  gap: var(--space-4);
  padding-bottom: var(--space-6);
  border-bottom: var(--border-width) solid var(--border);
}

.gallery-head h1 {
  margin: var(--space-1) 0;
  font-size: var(--text-4xl);
}

.gallery-narrow {
  max-width: 24rem;
}

.gallery-section {
  display: grid;
  gap: var(--space-4);
  padding-block: var(--space-8);
  border-bottom: var(--border-width) solid var(--border);
}

.gallery-section h2 {
  margin: 0;
}

.swatches {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(10rem, 1fr));
  gap: var(--space-3);
  margin: 0;
  padding: 0;
  list-style: none;
}

.swatches li {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  font-size: var(--text-sm);
}

.swatch {
  flex: none;
  width: var(--space-8);
  height: var(--space-8);
  border: var(--border-width) solid var(--border);
  border-radius: var(--radius-sm);
}

.type-row {
  display: flex;
  align-items: baseline;
  gap: var(--space-4);
  margin: 0;
  line-height: var(--leading-snug);
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.type-row.display {
  font-family: var(--font-display);
  font-weight: var(--weight-bold);
  letter-spacing: var(--tracking-tight);
}

.type-label {
  flex: none;
  width: 3rem;
  color: var(--subtle);
  font-size: var(--text-xs);
}

.form-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(16rem, 1fr));
  gap: 0 var(--space-4);
}

.span-2 {
  grid-column: 1 / -1;
}

.cards {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(16rem, 1fr));
  gap: var(--space-4);
}

.mt {
  margin-top: var(--space-4);
}
</style>
