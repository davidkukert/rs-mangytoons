# Painel administrativo (apps/admin-web)

SPA Nuxt (`ssr: false`, porta 3001) que usa **somente** a API GraphQL, como o leitor.
Toda regra de permissão é aplicada pela API; o painel apenas esconde o que o operador
não pode usar.

## Acesso

- Só entra quem tem a permissão `admin.access`. Contas sem ela são desconectadas no
  login ("Esta conta não tem acesso ao painel.").
- O menu lateral e o middleware global (`app/middleware/access.global.ts`) usam o mapa
  de `app/utils/navigation.ts`: cada seção exige uma das permissões listadas; uma
  rota sem permissão leva a `/sem-acesso`, e a página inicial redireciona para a
  primeira seção permitida.
- A sessão do painel é independente da do leitor (origens diferentes) e usa o mesmo
  cliente com renovação automática de token (`packages/web-core`).

## Estrutura

- **Barra lateral** com ícones, em grupos (Conteúdo, Pessoas, Sistema; grupos sem
  seção permitida somem). Recolhível para só ícones (o nome aparece na dica e para
  leitores de tela), lembrado por navegador (`mt.admin.sidebar`). Abaixo de 960 px
  vira uma gaveta aberta pelo botão "Abrir menu".
- **Barra superior**: trilha (seção + passos da página; páginas de detalhe usam
  `useTrail()`), "Pesquisar" (`Ctrl K`/`⌘K`), menu de tema e menu da conta (nome,
  cargo legível e "Sair").
- **Pesquisa rápida** (`CommandPalette`): seções permitidas e "Nova obra" (sem
  acento ou maiúsculas), obras e usuários a partir de 2 letras, conforme as
  permissões. Setas, `Home`/`End` e Enter; padrão combobox + listbox.
- **Tema**: Sistema (padrão), Claro ou Escuro, guardado em `mt.admin.theme`.
- **Tabelas** (`UiDataTable`): cabeçalho que acompanha a rolagem, ordenação pelo
  cabeçalho (quando a API permite), densidade confortável/compacta comum a todas
  (`mt.admin.density`), seleção com barra de ações em massa, skeleton e estado
  vazio. Links nas células não são sublinhados até o hover.
  Abaixo de 640 px cada linha vira um cartão: a primeira coluna com rótulo é o
  título, e colunas com `block: true` ocupam a largura toda.

## Seções

| Rota | Permissão | Conteúdo |
|------|-----------|----------|
| `/` | `dashboard.read` | indicadores com variação contra o período anterior (pede `2 × dias` à API) e link para a lista; gráfico de leitores ativos por dia (hover e setas mostram o valor do dia, tabela em "Ver tabela", estado "Sem leitores no período"); obras mais lidas com capa — query `adminDashboard`, períodos de 7 a 90 dias |
| `/estatisticas` | `stats.view` | leituras por dia (por semana no período de 1 ano), quantas terminam e quantas são de visitantes, contas novas e, com `billing.manage`, assinaturas; obras e capítulos mais lidos; `?obra=` mostra uma obra com todos os capítulos e onde as pessoas param; CSV de cada tabela — query `siteStats` |
| `/obras` | `works.manage` ou `chapters.manage` | busca, filtros por tipo e publicação, ordenação (seletor ou cabeçalho), lixeira (`?aba=lixeira`), paginação por cursor e ações em massa (`bulkWorkAction`) com confirmação e relatório por item |
| `/obras/nova`, `/obras/:id` | idem | formulário em seções (Informações, Classificação, Créditos, Capa, Link) com pré-visualização do leitor, opção de mostrar aos leitores a data dos próximos capítulos, seleção múltipla com busca e criação rápida (`taxonomy.manage`), barra de salvar e aviso ao sair sem salvar; capa enviada junto com "Salvar"; em obras novas, "Buscar dados" preenche o formulário a partir de uma fonte ligada (`SourceDialog.vue`), com a capa nos resultados e na revisão; nas existentes, compara campo a campo e leva ao formulário só o que for marcado (listas apenas ganham itens); publicar/despublicar/arquivar/lixeira/restaurar, exclusão definitiva (`content.purge`, exige digitar o slug); abas de volumes e capítulos (criação, ordem de leitura, renomear volume em diálogo) e histórico de auditoria |
| `/obras/:id?aba=desempenho` | `dashboard.read` | leitores, favoritos, biblioteca, nota média, leitura por capítulo (quem abriu, terminou e parou) e distribuição das notas (`workInsights`) |
| `/relatos` | `reports.manage` ou `comments.moderate` | abas com os problemas relatados por capítulo, a fila de comentários, a de listas públicas, a de perfis e as regras (palavras proibidas, suspensões, ligar e desligar); a contagem no menu vem de `usePendingCounts` |
| `/vitrine` | `showcase.manage` | destaques do início, coleções e avisos (abas); listas ordenadas com `UiOrderedList` e escolha de obras com `WorkPicker` |
| `/obras/:id/capitulos/:capitulo` | `chapters.manage` | dados do capítulo, lista "Antes de publicar" (páginas, ordem e dados salvos, sem envio pendente; aviso se a obra não está publicada), envio com progresso por arquivo, grade reordenável (arrastar, botões ou teclado com anúncios), substituir/remover página, remoção em lote e pré-visualização vertical; publicar agora ou agendar (`works.publish`), com a data no fuso do navegador |
| `/obras/:id/importar` | `chapters.manage` + `media.upload` | importação de ZIP/CBZ, abertos no navegador (`utils/zip.ts`): cada CBZ, ou pasta de um ZIP, vira um capítulo; tabela para conferir número, título e volume deduzidos dos nomes; envio em lotes que continua de onde parou após quedas, sem duplicar páginas (`utils/import-runner.ts`); no fim, publicar ou agendar com intervalo (`works.publish`) |
| `/criadores` | `taxonomy.manage` | autores e artistas: busca, criação, edição, exclusão e restauração |
| `/taxonomias` | `taxonomy.manage` | gêneros, categorias e tags em abas |
| `/usuarios`, `/usuarios/:id` | `users.read` | busca e filtros; detalhe com cargos (`roles.manage`), situação da conta com motivo e encerramento de sessões e desligamento das duas etapas de quem perdeu o celular (`users.manage`), sessões e eventos de segurança |
| `/seguranca` | `security.manage` | exigir duas etapas da equipe, liberar obras adultas e escolher a versão mínima do aplicativo; tudo começa desligado |
| `/minha-conta` | qualquer pessoa do painel | a própria verificação em duas etapas (`UiTwoFactor`); única página que abre enquanto `needsTwoFactor` |
| `/cargos` | `roles.manage` | cargos e suas permissões; remover permissões ou excluir um cargo pede confirmação |
| `/assinaturas` | `billing.manage` | vendas e devoluções, planos e preços, moedas (pacotes, carteira de um leitor, capítulos mais liberados), acesso de cortesia, dados de quem vende e o botão que liga as vendas. Os capítulos pagos de cada obra ficam na aba "Volumes e capítulos" dela |
| `/grupos`, `/grupos/:id` | `groups.manage` | grupos de tradução: busca, criação, textos, links, imagem e situação. Os créditos dos capítulos ficam na obra, em "Volumes e capítulos" |
| `/grupos/revisao` | `groups.manage` | capítulos enviados (abrem no editor, onde se aprova ou devolve), obras sugeridas, pedidos de cadastro (com a chave que liga o formulário no site) e denúncias; o total aparece no menu |
| `/meu-grupo`, `/meu-grupo/:id` | pessoa de um grupo ativo | obras liberadas, equipe, leituras e, para o líder, a página do grupo. `/meu-grupo/:id/obras/:obra` cria e lista capítulos; o editor (`ChapterEditor`) e a importação (`ChapterImport`) são os mesmos da equipe do site |
| `/direitos-autorais` | `copyright.manage` | pedidos de retirada, com prazo de 5 dias: tirar do ar, recusar, responder à contestação e pôr de volta. Quem publica vê o aviso e contesta na página da obra |
| `/paginas` | `pages.manage` | textos de Sobre, Termos de uso, Privacidade e Direitos autorais, com prévia e volta ao original. Títulos, listas, negrito e links em Markdown simples (`UiRichText`), nunca HTML |
| `/anuncios` | `ads.manage` | anúncios próprios: anunciante, imagens com prévia, link, período, lugares, gêneros e peso; pausar, excluir, desligar todos de uma vez e ver exibições e cliques por dia, com CSV; rede do Google: conta e o que aparece em cada lugar |
| `/fontes` | `sources.manage` | ligar e desligar as fontes públicas de dados, com o resumo das regras de cada uma |
| `/envios` | `deliveries.manage` | situação do push e do e-mail, totais de 7 dias, o que falhou (com novo envio) e e-mail de teste |
| `/auditoria` | `audit.read` | registros filtráveis por entidade, ação e ID, com diferenças `antes → depois` |

## Envio de páginas

- Substituir uma página não existe na API: o painel envia a nova imagem, coloca-a
  no lugar da antiga (`reorderPages`) e remove a antiga (`deletePages`). Fica
  bloqueado enquanto houver uma nova ordem não salva.

- Aceita JPEG, PNG, WebP, GIF, AVIF, TIFF e BMP de até 20 MB cada; a API converte para WebP. A verificação no navegador é só
  uma conveniência: a API valida o conteúdo real (assinatura e dimensões).
- Os arquivos são ordenados pelo nome em ordem natural (`2.png` antes de `10.png`) e
  enviados em lotes de até 10 arquivos / 30 MB (a API converte antes de responder, e o Cloudflare espera 100 s)
  pela especificação *GraphQL multipart request*, com barra de progresso (XHR).
- Se a API responder `UPLOAD_TOO_SLOW` (imagens grandes demais para converter juntas), o painel repete o
  lote com metade das imagens e segue nesse ritmo até a página ser fechada.
- Cada lote é tudo-ou-nada na API. Se um lote falhar, os já enviados permanecem e a
  fila mantém o restante para tentar de novo.
- Antes de cada envio o token é renovado se estiver perto de expirar.

## Organização

- `app/utils/` — lógica pura testada em `tests/unit`: navegação/permissões (grupos,
  seção da rota, nomes dos cargos), painel (períodos, variação, escala), formulário
  da obra (`work-form`), reordenação por teclado e checagens de publicação, upload
  (campos multipart, ordenação, validação, lotes), reordenação e formatação.
- `app/composables/` — `useApi`/`useSession`, `useAdminTheme`, `useTrail`,
  `useTableDensity`, `useAsync`, `usePagedList` (cursor),
  `useConfirm` (diálogo de confirmação), `useToast`/`withFeedback`, `useUpload`.
- `app/components/` — `AdminNav`, `CommandPalette`, `ActivityChart`, `WorkForm`,
  `WorkPreview`, `CoverInput`, `PageUploader`, `PageGrid`, `ConfirmDialog` (`<dialog>` modal; ações irreversíveis exigem
  digitar um texto), `ToastHost` (região `aria-live`), `StateBlock` (carregando, erro
  com nova tentativa, vazio), `NamedEditor`,
  `AuditChanges`, badges.
- `app/graphql/` — documentos e tipos das operações usadas.

## Desenvolvimento

```bash
scripts/dev-api.sh            # API em http://127.0.0.1:8787
scripts/dev-admin.sh          # painel em http://localhost:3001
cd apps/admin-web && npm run lint && npm run typecheck && npm test
```

O seed cria `admin@example.local` com o cargo administrador; a senha é exibida uma
única vez (ou defina `SEED_ADMIN_PASSWORD` antes do seed).
