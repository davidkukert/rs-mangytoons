# ui — design system

Camada Nuxt ([Nuxt layer](https://nuxt.com/docs/guide/going-further/layers)) com a
identidade visual compartilhada pelo leitor e pelo painel. Os dois apps a usam com
`extends: ['../../packages/ui']` no `nuxt.config.ts`.

## Conteúdo

| Caminho | O que é |
|---------|---------|
| `app/assets/css/tokens.css` | **Único lugar com valores crus**: cores (temas claro, escuro e sépia), tipografia, espaçamento, raios, sombras, camadas (z-index), animações |
| `app/assets/css/fonts.css` + `app/assets/fonts/` | Inter e Bricolage Grotesque (variáveis, subconjuntos latin/latin-ext, SIL OFL 1.1) servidas pelo próprio app (`font-src 'self'`) |
| `app/assets/css/base.css` | Reset, tipografia, utilitários (`stack`, `cluster`, `container`, `sr-only`) e as classes base (`.btn`, `.input`, `.field`, `.card`, `.chip`, `.badge`, `.alert`, `.table`, `.skeleton`) |
| `app/components/Ui*.vue` | Componentes (importados automaticamente) |
| `app/composables/useUiToast.ts` | Fila de notificações exibida por `<UiToastHost>` |
| `app/composables/useDeviceId.ts` | Nome aleatório deste navegador, para o progresso e o aviso de aparelho novo |
| `app/utils/ui.ts` | Tipos compartilhados (`UiOption`, `UiMenuEntry`, `UiTab`, `UiTone`) |
| `app/utils/images.ts` | `srcsetOf(image)` e `smallestUrl(image, minWidth)` para as cópias reduzidas das capas (`Image.variants`) |
| `gallery/UiGallery.vue` | Galeria em `/_ui` (só em desenvolvimento ou com `NUXT_UI_GALLERY=1`) |
| `tests/contrast.test.ts` | Contraste WCAG AA de todos os pares de tokens, nos três temas |
| `tests/images.test.ts` | `srcset` e escolha da menor cópia |

## Temas

As cores usam `light-dark(<claro>, <escuro>)`. O tema vem do atributo
`data-theme` no `<html>`: `light`, `dark`, `sepia` ou ausente (segue o sistema).
Para ler a cor resolvida em JavaScript, use `getComputedStyle(el).backgroundColor`
(o valor de `--bg` não é uma cor simples).

## Componentes

| Componente | Uso |
|------------|-----|
| `UiButton` | Botão ou link (`to`/`href`). Variantes `primary`, `secondary`, `ghost`, `danger`, `danger-solid`, `link`; tamanhos `sm`, `md`, `lg`; `icon`, `iconRight`, `loading`, `block` |
| `UiIconButton` | Botão só com ícone; `label` é o nome acessível e a dica (tooltip) |
| `UiField` | Rótulo + controle + ajuda + erro. Liga `id`, `aria-describedby`, `aria-invalid` e `required` do controle interno |
| `UiInput`, `UiTextarea`, `UiSelect` | Controles de formulário (`v-model`); `UiSelect` é o `<select>` nativo |
| `UiBadge` | Selo de status (`tone`: `neutral`, `accent`, `ok`, `warn`, `danger`, `info`, `solid`) |
| `UiChip` | Pílula: link (`to`), alternável (`pressed`) ou removível (`removable` + `removeLabel`), com `count` opcional |
| `UiCard` | Superfície com `header`/`footer`; `interactive` eleva no hover |
| `UiSkeleton` | Espaço reservado de carregamento (bloco ou `lines`) |
| `UiEmptyState` | Lista vazia ou busca sem resultados, com ações |
| `UiLogo` | Marca (balão com "M") + nome; `markOnly`, `size`, `suffix` (ex.: "admin") |
| `UiDialog` | Diálogo modal (foco preso, Esc, retorno do foco); `persistent` impede fechar clicando fora; `placement="top"` para buscas (acima do teclado virtual) |
| `UiDrawer` | Gaveta lateral ou inferior (`side`); `:modal="false"` deixa a página visível e utilizável atrás (ajustes com pré-visualização) |
| `UiMenu` | Menu de ações (`items: UiMenuEntry[]`) com navegação por setas; `title` no topo, itens com `heading` (título de seção), `separated` e `checked` (item marcável, ex.: tema ativo). O gatilho (slot `trigger`) deve ser um `<button>` |
| `UiPopover` | Painel ancorado a um botão (`v-model:open`), para conteúdo que não é lista de ações. Esc ou clique fora fecha e devolve o foco. O gatilho (slot `trigger`) deve ser um `<button>`; o nome dele também nomeia o painel |
| `UiDataTable` | Tabela de dados: `columns: UiColumn[]` (`sortable`, `sortDir`, `align`, `width`, `hideLabel`), `rows`, `rowKey`, `label`; `v-model:sort` (o pai ordena; `aria-sort` no cabeçalho), `v-model:density` (`comfortable`/`compact`), `selectable` + `v-model:selected` + `selectLabel`, `loading` (skeleton; com linhas, esmaece), estado vazio (`emptyTitle`, `emptyDescription`, `emptyIcon`). Slots `cell-<key>`, `toolbar`, `bulk`, `footer`, `empty`. O cabeçalho fica fixo abaixo de `--ui-dt-sticky-top` |
| `UiMultiCombobox` | Seleção múltipla com busca (combobox + listbox `aria-multiselectable`): `id`, `label`, `options: { id, name }[]`, `v-model` (ids), `hint`; escolhidos viram chips removíveis; setas, Enter, Backspace (remove o último) e Esc; `creatable` + `noun` oferecem "Criar …" e emitem `create(nome)` (`creating` mostra o andamento) |
| `UiTabs` | Abas; o conteúdo de cada aba vai num slot com o nome do `value` |
| `UiOrderedList` | Linhas em ordem escolhida pela pessoa, movidas com botões (`v-model`, `label`); conteúdo no slot padrão e ações no slot `actions` |
| `UiTooltip` | Dica curta no hover e no foco |
| `UiQrCode` | QR em SVG, sempre preto no branco (`text`, `label`) |
| `UiTwoFactor` | Ligar, desligar e renovar códigos da verificação em duas etapas; recebe `status`, `request` e `describeError` do app |
| `UiToastHost` + `useUiToast()` | Notificações temporárias (`success`, `error`, `info`) |
| `UiSpinner` | Indicador de carregamento |

Os primitivos acessíveis (diálogo, menu, abas, tooltip, toast) vêm do
[Reka UI](https://reka-ui.com/), e os ícones do [Lucide](https://lucide.dev/)
(`lucide-vue-next`). Ícones decorativos levam `aria-hidden="true"`.

Quando usar cada componente e cada token:
[`docs/frontend/design-system.md`](../../docs/frontend/design-system.md).

## Comportamentos globais

- Entrada de página: fade curto em CSS no conteúdo de `#conteudo` (`base.css`),
  sem `<Transition>` do Vue, para a página anterior sair do DOM na hora (nada de
  clicar numa página que está saindo); com movimento reduzido, nada.
- Foco: `:focus-visible` com contorno de 3 px em `--focus` para tudo.
- Alto contraste (`forced-colors`): itens destacados (`[data-highlighted]`,
  opções selecionadas, `aria-current="page"`) ganham contorno.

## Regras

- Cores, raios, sombras, fontes e z-index só por token. O Stylelint dos apps
  (`npm run lint:css`) recusa hex, `rgb()`/`hsl()`, nomes de cor e valores soltos
  nessas propriedades.
- Dentro desta camada, espaçamentos (`padding`, `margin`, `gap`) também só usam a
  escala `--space-*` (`stylelint.config.mjs`).
- Nada de estilo inline em atributo HTML: a CSP de produção é `style-src 'self'`.
  Vínculos `:style` do Vue são aplicados via CSSOM e funcionam.

## Dependências

A camada não tem `node_modules`: `reka-ui` e `lucide-vue-next` são instalados em
cada app, e o `nuxt.config.ts` da camada aponta os imports (e os tipos de `vue`)
para o `node_modules` do app que a usa. Ao adicionar uma dependência à camada,
instale-a nos dois apps e inclua o nome em `SHARED_DEPS`.

## Verificação

- `npm run lint` e `npm test` em `apps/reader-web` cobrem a camada (ESLint,
  Stylelint e contraste).
- Testes visuais: ver `e2e/README.md` ("Regressão visual").
