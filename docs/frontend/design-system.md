# Guia do design system

Como desenhar telas novas no leitor e no painel sem reinventar nada. A referência
técnica (props, arquivos, regras de lint) fica em
[`packages/ui/README.md`](../../packages/ui/README.md); a galeria viva fica em `/_ui`
(em desenvolvimento ou em builds com `NUXT_UI_GALLERY=1`).

## Princípios

1. **O conteúdo é o protagonista.** Capas e páginas carregam a cor; a interface usa
   superfícies neutras e reserva o magenta (`--accent`) para a ação principal da
   tela, o item ativo e o foco de marca. Uma tela tem no máximo um botão `primary`
   por região.
2. **Tudo por token.** Cor, espaço, raio, sombra, camada e tempo de animação vêm de
   `tokens.css`. Se um valor não existe, discuta um token novo em vez de escrever o
   número na tela.
3. **Teclado, leitor de tela e zoom primeiro.** Todo fluxo funciona sem mouse, com
   foco visível, nomes acessíveis e sem rolagem horizontal até 400% de zoom (os
   testes `accessibility.spec.ts` verificam axe, 200% e 400%).
4. **Estados completos.** Toda área que busca dados tem carregando (skeleton com a
   mesma geometria), vazio (com próxima ação), erro (com "Tentar novamente") e
   sucesso.
5. **Movimento curto e opcional.** Transições de 120–320 ms (`--duration-*`) só para
   orientar (entrada de página, abertura de menu, progresso). Com
   `prefers-reduced-motion` elas viram instantâneas.

## Tokens

| Grupo | Tokens | Quando usar |
|-------|--------|-------------|
| Superfícies | `--bg`, `--surface`, `--surface-2`, `--surface-3`, `--reader-bg`, `--overlay` | `--bg` é o fundo da página; `--surface` cartões, diálogos e tabelas; `-2`/`-3` hover, campos desabilitados e trilhos; `--reader-bg` só no visualizador; `--overlay` atrás de modais |
| Texto | `--fg`, `--muted`, `--subtle` | `--fg` conteúdo; `--muted` metadados e ajuda; `--subtle` só para texto grande ou decorativo (contraste menor) |
| Bordas | `--border`, `--border-strong` | `--border` separa superfícies; `--border-strong` contorna controles de formulário (3:1, WCAG 1.4.11) |
| Marca | `--accent`, `--accent-hover`, `--accent-fg`, `--accent-text`, `--accent-soft`, `--accent-soft-fg` | Ação principal, item ativo, progresso. `--accent` é preenchimento (o mesmo magenta em todos os temas, com `--accent-fg` por cima); para texto e ícone na cor da marca use `--accent-text`. `-soft` para fundos de destaque (chip ativo, selo) com `-soft-fg` por cima |
| Status | `--ok`, `--warn`, `--danger`, `--info` e `*-soft` | Só para estado (publicado, rascunho, erro, aviso), sempre com texto ou ícone junto: a cor nunca é a única pista. `--danger-solid` (com `--danger-fg`) só preenche o botão que destrói algo |
| Foco | `--focus` | Contorno de `:focus-visible` (3 px, aplicado globalmente em `base.css`) |
| Tipografia | `--font-sans` (Inter), `--font-display` (Bricolage Grotesque), `--text-2xs`…`--text-5xl`, `--weight-*`, `--leading-*`, `--tracking-*` | Display para títulos e marca; Inter para todo o resto. Corpo em `--text-base`; metadados `--text-sm`/`--text-xs` |
| Espaço | `--space-0`…`--space-20` (escala de 4 px) | Dentro de componentes `1`–`4`; entre blocos `6`–`10`; entre seções `12`–`20` |
| Controles | `--control-h-sm`, `--control-h`, `--control-h-lg`, `--control-px` | Altura de botões e campos (alvo mínimo de toque de 24 px; no celular use `md` ou `lg`) |
| Forma | `--radius-xs`…`--radius-full`, `--border-width`, `--shadow-sm`/`md`/`lg` | `md` controles e capas, `lg`/`xl` cartões e painéis, `full` pílulas. Sombra `sm` em repouso, `md` em hover/menus, `lg` em modais |
| Camadas | `--z-raised`, `--z-sticky`, `--z-header`, `--z-overlay`, `--z-modal`, `--z-toast`, `--z-tooltip` | Nunca um número solto: escolha a camada pelo papel |
| Movimento | `--duration-fast`/`base`/`slow`, `--ease-out`, `--ease-in-out` | `fast` hover e cor; `base` abrir/fechar; `slow` só para entradas grandes |
| Layout | `--container-max`, `--container-gutter` | Largura máxima do conteúdo (classe `.container`) |

Temas: claro, escuro (padrão do leitor) e sépia. Claro e escuro usam cinzas quase
neutros, para não competir com as capas; o sépia usa tons de papel. O tema é aplicado antes da
primeira pintura (script em `apps/reader-web/nuxt.config.ts`), então telas novas
não precisam tratar "flash" de tema. Teste sempre nos três: a galeria aceita
`/_ui?tema=dark`.

## Componentes: qual usar

| Preciso de… | Use | Evite |
|-------------|-----|-------|
| Ação | `UiButton` (`primary` para a principal, `secondary` para as demais, `ghost` em barras, `danger` para destrutivas) | `<a>` estilizado como botão para ações; vários `primary` lado a lado |
| Ação só com ícone | `UiIconButton` com `label` (vira nome acessível e dica) | Ícone sem nome |
| Campo de formulário | `UiField` + `UiInput`/`UiTextarea`/`UiSelect` | Rótulo só como placeholder |
| Escolher vários de uma lista grande | `UiMultiCombobox` (busca, chips, criação rápida) | Dezenas de checkboxes |
| Filtro liga/desliga ou etiqueta | `UiChip` (`pressed`, `removable`, `to`) | Botões com cara de chip |
| Estado de um item | `UiBadge` com `tone` | Texto colorido solto |
| Lista de dados com ações | `UiDataTable` (ordenação, seleção, densidade, vazio) | `<table>` montada à mão |
| Confirmar algo destrutivo | `useConfirm()` no painel (com `typeToConfirm` quando não há volta); `UiDialog` no leitor | `window.confirm` |
| Tarefa curta sem sair da tela | `UiDialog` (`persistent` se houver formulário) | Página nova para um campo só |
| Ajustes com a página visível atrás | `UiDrawer` com `:modal="false"` | Diálogo que esconde o que está sendo ajustado |
| Ações de um item | `UiMenu` (gatilho é um `<button>`) | Muitos botões por linha |
| Conteúdo curto preso a um botão (ex.: notificações) | `UiPopover` | `UiMenu` com algo que não é ação |
| Retorno de uma ação | `useUiToast()` (o painel tem o atalho `useToast()`; sucesso ou erro, some sozinho) | Alerta permanente para algo que já passou |
| Erro que exige atenção na tela | `.alert` com `role="alert"`, ou erro do campo no `UiField` | Toast para erro de validação |
| Carregando | `UiSkeleton` com a forma final; `UiSpinner` só dentro de botões e áreas pequenas | Tela em branco ou spinner de página inteira |
| Lista vazia ou sem resultados | `UiEmptyState` com a próxima ação | "Nenhum resultado" sem saída |
| Seções da mesma tela | `UiTabs` | Abas para navegar entre páginas (use links) |
| Capa de obra | `WorkCover` (leitor) com `sizes` do tamanho exibido; `eager` só acima da dobra | `<img>` sem `width`/`height` |

## Padrões

- **Formulários longos:** seções com âncoras, barra de salvar fixa que aparece com
  alterações e aviso ao sair sem salvar (ver `WorkForm` no painel).
- **Listas reordenáveis:** arrastar e também teclado (Espaço pega, setas movem,
  Espaço solta, Esc cancela) com anúncio em região `aria-live` (ver `PageGrid`).
- **Envio de arquivos:** soltar ou escolher, fila com progresso por arquivo e
  estado de cada um (ver `PageUploader`).
- **Imagens:** a API devolve cópias menores das capas (`Image.variants`, 160/320/
  640 px). Use `srcsetOf(image)` com `sizes` no `<img>` e `smallestUrl(image)` para
  miniaturas e fundos desfocados (o desfoque esconde a resolução baixa).
- **Navegação:** cada página define o título (`useHead`); o `<NuxtRouteAnnouncer>`
  lê o título novo após cada navegação, e a transição de página é só um fade.
- **Alto contraste do Windows:** os itens destacados de menus e listas ganham
  contorno em `forced-colors` (`base.css`). Ao criar um destaque só com fundo,
  inclua o seletor lá.

## Checklist de uma tela nova

- [ ] Só tokens (o Stylelint confere) e nenhum `style="…"` em HTML (CSP).
- [ ] Título da página, um `h1`, hierarquia de títulos sem saltos.
- [ ] Carregando, vazio, erro e sucesso.
- [ ] Teclado do começo ao fim; foco visível; foco devolvido ao fechar overlays.
- [ ] axe sem violações (`expectAccessible` no E2E) nos temas usados.
- [ ] 390 px (celular), 640 px (200% de zoom) e 320 px (400%) sem rolagem lateral.
- [ ] Imagens com `width`/`height`, `alt` (ou `alt=""` se decorativa), `srcset` e
      `loading="lazy"` abaixo da dobra.
- [ ] Referência visual atualizada se a tela estiver na suíte visual.
