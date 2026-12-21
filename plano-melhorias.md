# Plano de melhorias --- design e experiência (v0.2)

## 1. Objetivo

A v0.1.0 entregou tudo o que o plano de desenvolvimento pedia: API,
leitor, painel, segurança, observabilidade e deploy. Ela funciona, mas
**parece um protótipo**. Este plano define as melhorias da próxima
versão, com foco principal no **design visual e na experiência de uso**
do leitor e do painel administrativo, sem perder o que já está garantido
(acessibilidade, CSP restrita, testes E2E e CI verde).

Regras de execução (as mesmas do plano anterior):

-   um commit por fase, com a mensagem indicada;
-   `scripts/check.sh` e os E2E precisam passar antes de cada commit;
-   nenhuma regressão de acessibilidade (axe sem violações) nem de CSP
    (`style-src 'self'`, `font-src 'self'`, sem CDN externo);
-   conteúdo de demonstração apenas fictício ou autorizado.

## 2. Diagnóstico da v0.1.0

Avaliação feita com capturas reais das duas aplicações (desktop
1366×860 e celular 390×844) usando o banco de seed.

### 2.1 Problemas transversais

  -----------------------------------------------------------------------
  Problema                              Efeito
  ------------------------------------- ---------------------------------
  Fonte do sistema (`system-ui`) e sem  Sem identidade; parece um
  escala tipográfica definida           formulário genérico

  Logo é só texto colorido; nenhum      A marca não é reconhecível
  ícone, favicon próprio ou ilustração

  Nenhuma biblioteca de ícones; ações   Botões verbosos ("Entre para
  são só texto ou setas ("←", "‹")      salvar na biblioteca"), pouca
                                        leitura rápida

  Tokens de cor duplicados e diferentes Leitor (rosa) e painel (azul)
  em `reader-web` e `admin-web`         não parecem o mesmo produto;
                                        manutenção duplicada

  Sem escala de espaçamento, sombras,   Telas "chapadas": tudo é borda
  raios e elevação                      cinza de 1px sobre fundo cinza

  Sem estados de carregamento visuais   Saltos de layout e telas vazias
  (skeleton) nem transições             enquanto carrega

  Capas e páginas do seed são           O produto parece vazio mesmo com
  gradientes sem título nem arte        conteúdo
  -----------------------------------------------------------------------

### 2.2 Leitor (`apps/reader-web`)

-   **Cabeçalho:** o seletor de tema é um `<select>` ("Claro") no topo,
    ocupando espaço nobre. No celular o cabeçalho quebra em três linhas
    (logo, busca + tema, botões) e consome cerca de 140px antes do
    conteúdo. Não há navegação inferior no celular.
-   **Início:** só existem listas de capas iguais ("Novos capítulos",
    "Populares"). Falta um destaque (hero), não há hierarquia entre as
    seções e, com poucas obras, a grade deixa metade da largura vazia
    (`auto-fill` com colunas fixas).
-   **Cartões de obra:** não mostram selos (tipo, situação, "novo
    capítulo", classificação), não têm hover nem foco elaborados, e o
    texto "Manhwa · Cap. 3" é pequeno e de baixo contraste.
-   **Catálogo:** os filtros ficam num cartão grande e sempre aberto, que
    empurra os resultados para baixo. Os chips não mostram contagem nem
    indicam quais filtros estão ativos, e não existe "limpar filtros".
    No celular, os filtros deveriam ficar numa gaveta.
-   **Página da obra:** a capa é pequena, os metadados aparecem como
    tabela de rótulos, "Favoritos 0" é exibido e não há banner ou fundo
    que dê personalidade. A lista de capítulos não marca o que já foi
    lido nem o que é novo, e não tem busca ou salto para capítulo.
-   **Leitor de capítulo:** as barras superior e inferior são brancas e
    fixas, competem com a página e cobrem parte dela. A página não cabe
    na viewport por padrão, o fundo é claro (cansa a leitura) e não há
    ocultação automática da interface, zonas de toque visíveis nem
    transição para o próximo capítulo.
-   **Entrar/Cadastro:** um cartão solto no meio da tela, sem marca nem
    contexto.
-   **Rodapé:** uma linha de texto só.

### 2.3 Painel (`apps/admin-web`)

-   **Estrutura:** a barra lateral não tem ícones e não colapsa. O topo
    mostra os cargos crus ("operador_e2e (admin, reader)"). Não há
    breadcrumbs, menu de usuário nem alternância de tema (só segue
    `prefers-color-scheme`).
-   **Painel inicial:** com 6 KPIs, o último quebra sozinho em uma
    segunda linha. O gráfico "Leitores ativos por dia" com valores zero
    parece quebrado (caixas cinzas vazias). Os links das tabelas são
    sublinhados em azul padrão.
-   **Formulário da obra:** é um formulário único e longo. Gêneros,
    categorias, tags, autoria e arte usam listas de checkboxes com
    rolagem interna, e não se vê o que já foi selecionado sem rolar. O
    botão "Salvar" fica só no fim e não há indicação de alterações não
    salvas.
-   **Editor de capítulo:** funciona, mas o upload, a ordenação e a
    pré-visualização de páginas são pouco visuais.
-   **Tabelas e listas:** sem densidade ajustável, sem ações em massa,
    sem estado vazio ilustrado.

## 3. Direção visual proposta

-   **Personalidade:** "estante noturna de quadrinhos". Fundo escuro como
    padrão do leitor (o tema claro continua disponível), capas como
    protagonistas e cor de destaque viva usada com moderação.
-   **Marca única:** um logotipo (símbolo + nome), um favicon e uma
    paleta compartilhada entre o leitor e o painel. O painel usa a mesma
    base com variação mais sóbria e densa.
-   **Tipografia:** uma fonte de títulos com personalidade e uma fonte
    de texto legível, ambas **auto-hospedadas** (pacotes `@fontsource`,
    sem Google Fonts, por causa da CSP). Escala modular de 12 a 48px.
-   **Ícones:** um conjunto de ícones SVG com tree-shaking (proposta:
    Lucide), sempre com rótulo acessível ou `aria-hidden`.
-   **Elevação e forma:** escala de raios (4/8/12/20), duas ou três
    sombras e superfícies em camadas, no lugar de "borda cinza em tudo".
-   **Movimento:** transições curtas (150–250ms) em hover, abertura de
    gavetas e troca de página, respeitando `prefers-reduced-motion`.
-   **Componentes acessíveis:** usar primitivos *headless* (proposta:
    Reka UI) para combobox, menu, diálogo, gaveta, abas e tooltip.
    Assim o foco e o ARIA vêm prontos e o visual fica nosso. Evitar
    bibliotecas de componentes com estilo próprio, que imporiam outra
    identidade e CSS inline.

## 4. Fases

### Fase 1 --- Fundamentos do design system

**Escopo**

-   Criar `packages/ui` como **camada Nuxt** (Nuxt layer) consumida
    pelas duas aplicações, contendo:
    -   tokens em CSS custom properties: cores semânticas (claro,
        escuro, sépia), tipografia, espaçamento, raios, sombras,
        z-index e duração de animações;
    -   reset/base, utilitários de layout (`stack`, `cluster`, `grid`)
        e `sr-only`;
    -   componentes base: `UiButton` (variantes primary, secondary,
        ghost e danger; tamanhos; ícone; carregando), `UiIconButton`,
        `UiInput`, `UiSelect`, `UiTextarea`, `UiField` (rótulo, ajuda,
        erro), `UiBadge`, `UiChip`, `UiCard`, `UiSkeleton`,
        `UiEmptyState`, `UiDialog`, `UiDrawer`, `UiMenu`, `UiTabs`,
        `UiTooltip`, `UiToast`;
    -   fontes auto-hospedadas e o conjunto de ícones.
-   Migrar `main.css` dos dois apps para os tokens compartilhados,
    removendo a duplicação.
-   Página interna `/_ui` (só em desenvolvimento) com todos os
    componentes em todos os temas, para revisão visual.
-   **Regressão visual:** novo projeto Playwright com
    `toHaveScreenshot` para as telas principais em 390, 768 e 1366px,
    nos temas claro e escuro, rodando na CI.

**Critérios de aceite**

-   Nenhum valor de cor, espaçamento ou raio fixo fora dos tokens
    (verificado por lint de CSS, por exemplo stylelint com regra para
    custom properties).
-   axe sem violações em `/_ui` nos três temas; contraste AA verificado
    para todos os pares texto/fundo dos tokens.
-   A CSP de produção continua a mesma (sem `unsafe-inline`).

**Commit:** `feat(ui): add shared design system and visual regression tests`

### Fase 2 --- Identidade e estrutura do leitor

**Escopo**

-   Logotipo SVG, favicon, ícones PWA e `theme-color` por tema.
-   Novo cabeçalho:
    -   desktop: logo, navegação (Início, Catálogo, Biblioteca), busca
        com sugestões (combobox) e menu do usuário (perfil, tema, sair);
    -   celular: cabeçalho compacto de uma linha (logo + busca em ícone)
        e **barra de navegação inferior** (Início, Catálogo, Biblioteca,
        Perfil).
-   O seletor de tema sai do `<select>` e vai para o menu do usuário
    (ou um botão de ícone para visitantes).
-   Tema escuro como padrão para novos visitantes, respeitando
    `prefers-color-scheme` quando ele existir.
-   Rodapé com logo, links úteis (sobre, termos, contato) e aviso de
    conteúdo autorizado.

**Critérios de aceite**

-   O cabeçalho móvel ocupa no máximo 56px; a navegação inferior respeita
    `safe-area-inset-bottom`.
-   Todas as ações do cabeçalho funcionam por teclado; o E2E de
    navegação foi atualizado.

**Commit:** `feat(reader): redesign brand identity and app shell`

### Fase 3 --- Descoberta: início, cartões e catálogo

**Escopo**

-   **Conteúdo de demonstração:** gerar capas e páginas do seed com
    arte procedural legível (título, tipo, composição por obra) em vez
    de gradientes lisos, para que o produto não pareça vazio em
    desenvolvimento, nos E2E e nas capturas de regressão.
-   **Início:**
    -   hero em carrossel acessível com as obras em destaque, usando a
        capa desfocada como fundo, sinopse curta e CTA "Ler agora" ou
        "Continuar";
    -   trilhas horizontais com rolagem por arrasto e botões
        anterior/próximo: "Continuar lendo" (com barra de progresso no
        cartão), "Novos capítulos", "Recomendados", "Populares";
    -   uma seção por gênero em destaque.
-   **Cartão de obra:** selo de tipo, indicador de "novo" para capítulos
    das últimas 48h, situação, barra de progresso quando houver leitura,
    hover com leve elevação e foco visível. Variantes: `poster` (grade),
    `wide` (continuar lendo) e `compact` (listas e busca).
-   **Catálogo:**
    -   filtros numa barra lateral recolhível no desktop e numa gaveta
        no celular, com contagem de filtros ativos e "limpar tudo";
    -   chips de filtros ativos acima dos resultados;
    -   ordenação compacta e alternância de visualização (grade/lista);
    -   skeletons durante o carregamento e estado vazio ilustrado;
    -   grade que preenche a largura (`auto-fit`) com tamanho de capa
        consistente.

**Critérios de aceite**

-   CLS < 0,05 nas telas de descoberta (capas com dimensões
    reservadas).
-   O carrossel pausa com foco e hover, tem controles visíveis e não se
    move sozinho com `prefers-reduced-motion`.

**Commit:** `feat(reader): redesign home, work cards and catalog`

### Fase 4 --- Página da obra

**Escopo**

-   Cabeçalho com banner (capa ampliada e desfocada com gradiente),
    capa grande, título, títulos alternativos recolhíveis e selos
    (tipo, situação, ano, classificação, direção de leitura).
-   Ações principais: "Começar a ler" ou "Continuar cap. X", botão de
    ícone para biblioteca/favorito com estado, e compartilhar (copiar
    link).
-   Créditos (autoria e arte) como links/chips, e gêneros e tags como
    chips que levam ao catálogo filtrado.
-   Sinopse com "ler mais".
-   Lista de capítulos:
    -   marcação de **lido** e **novo**, e destaque do capítulo atual;
    -   busca ou salto para um número de capítulo e ordenação;
    -   agrupamento por volume quando existir;
    -   data relativa com a data completa em tooltip.
-   Não exibir métricas zeradas (por exemplo "Favoritos 0").
-   Seção "Obras parecidas" (mesmos gêneros).

**Dependência de API:** se a API ainda não expuser o estado lido por
capítulo para o usuário logado, adicionar o campo no schema GraphQL
(com teste) nesta fase.

**Commit:** `feat(reader): redesign work details and chapter list`

### Fase 5 --- Leitor imersivo

**Escopo**

-   Fundo escuro por padrão no modo de leitura, independente do tema do
    site (configurável).
-   Interface que **se oculta automaticamente**: some ao rolar ou após
    alguns segundos, e volta ao tocar no centro, mover o mouse ou usar
    teclado. As barras ficam translúcidas sobre o conteúdo, sem
    empurrá-lo.
-   Modos de ajuste: largura, altura (página inteira na tela) e
    original; largura máxima configurável para webtoon.
-   Modos de leitura: vertical contínuo (webtoon), página a página e
    página dupla no desktop, respeitando a direção de leitura da obra.
-   Zonas de toque (esquerda/direita/centro) com dica visual na primeira
    utilização; atalhos de teclado com painel de ajuda (`?`).
-   Indicador de progresso fino e uma miniatura ou número da página ao
    arrastar o controle.
-   Fim do capítulo: cartão com o próximo capítulo (capa e título),
    "voltar à obra" e avançar automaticamente ao continuar rolando
    (opcional).
-   Carregamento progressivo das páginas com placeholder no tamanho
    certo (sem saltos) e erro por página com "tentar novamente".
-   Painel "Ajustes" em gaveta, com pré-visualização imediata.

**Critérios de aceite**

-   Página inteira visível na viewport no modo "altura" em 1366×768 e
    390×844.
-   A interface oculta não bloqueia o leitor de tela (todos os controles
    continuam acessíveis por teclado e anunciados).
-   O E2E de leitura cobre a troca de modo, o atalho de teclado e o
    avanço de capítulo.

**Commit:** `feat(reader): immersive chapter reader experience`

### Fase 6 --- Biblioteca, perfil e autenticação

**Escopo**

-   Biblioteca com as abas atuais (Biblioteca, Favoritos, Histórico)
    redesenhadas, filtros de status da biblioteca como chips com
    contagem, cartões com progresso e últimas atualizações, ordenação,
    e estado vazio com CTA para o catálogo.
-   Perfil com avatar (iniciais ou imagem), seções em cartões
    (conta, segurança, preferências de leitura, sessões ativas) e
    feedback com toast.
-   Entrar, cadastro e recuperação de senha em layout dividido (arte da
    marca + formulário), com mostrar/ocultar senha, medidor de força da
    senha alinhado à política (mínimo de 10 caracteres) e mensagens de
    erro claras por campo.

**Commit:** `feat(reader): redesign library, profile and auth screens`

### Fase 7 --- Painel: estrutura e componentes

**Escopo**

-   Aplicar o design system ao painel, com a paleta compartilhada em
    variante "operacional" (mais densa e neutra).
-   **Barra lateral:** ícones, agrupamento (Conteúdo, Pessoas, Sistema),
    modo recolhido e gaveta no celular.
-   **Topo:** breadcrumbs, busca global (atalho `Ctrl+K` para ir a obras,
    usuários e páginas), menu do usuário com cargo legível e alternância
    de tema persistida.
-   **Painel inicial:**
    -   KPIs numa grade que se ajusta sem cartão órfão, com ícone,
        variação no período e link para a lista;
    -   gráfico de leitores ativos com eixo, rótulos, tooltip e **estado
        vazio explícito** ("Sem leitores no período");
    -   tabela "Obras mais lidas" com miniatura da capa.
-   **Tabelas:** componente `UiDataTable` com cabeçalho fixo, ordenação,
    densidade, seleção para ações em massa, paginação, skeleton e
    estado vazio. Links sem sublinhado padrão (sublinhado no hover).

**Commit:** `feat(admin): redesign admin shell, dashboard and tables`

### Fase 8 --- Painel: fluxos de conteúdo

**Escopo**

-   **Formulário da obra** dividido em seções com âncoras (Informações,
    Classificação, Créditos, Capa):
    -   gêneros, categorias, tags, autoria e arte em **combobox com
        múltipla seleção** (busca, chips do que foi selecionado e
        criação rápida quando permitido), no lugar das listas de
        checkboxes;
    -   **barra de ações fixa** (Salvar, Descartar) que aparece quando há
        alterações, com aviso ao sair com alterações não salvas;
    -   pré-visualização "como o leitor verá" do cartão e do cabeçalho
        da obra;
    -   capa com área de arrastar e soltar, recorte 2:3 sugerido e
        pré-visualização.
-   **Editor de capítulo:**
    -   upload de páginas em lote por arrastar e soltar, com progresso
        por arquivo;
    -   grade de miniaturas reordenável (arrastar e por teclado),
        substituir ou remover página;
    -   pré-visualização do capítulo no modo do leitor;
    -   indicadores de status (rascunho, publicado) e validações
        visíveis antes de publicar.
-   Demais telas (criadores, taxonomias, usuários, cargos, auditoria)
    migradas para os componentes novos, com diálogos de confirmação
    consistentes e toasts.

**Critérios de aceite**

-   A reordenação de páginas funciona sem mouse (teclado) e é anunciada
    ao leitor de tela.
-   Os E2E do painel foram atualizados para os novos componentes
    (combobox e barra de salvar).

**Commit:** `feat(admin): redesign work and chapter editing flows`

### Fase 9 --- Polimento, desempenho e acessibilidade

**Escopo**

-   Revisão de microinterações, transições de rota e estados de foco em
    todas as telas.
-   Imagens:
    -   variantes de tamanho para capas (miniatura, cartão, banner) com
        `srcset`/`sizes`, geradas no upload se a API ainda não as
        produzir;
    -   `fetchpriority="high"` na capa principal (LCP) e `lazy` no
        restante.
-   Metas de Lighthouse (celular): desempenho ≥ 90, acessibilidade 100,
    boas práticas ≥ 95, nas telas Início, Obra e Catálogo.
-   Teste manual com leitor de tela (NVDA) nos fluxos principais e zoom
    de 200%.
-   Atualizar `docs/` com o guia do design system (tokens, componentes,
    quando usar cada um) e capturas novas no README.

**Commit:** `perf(web): polish interactions, images and accessibility`

### Fase 10 --- Melhorias técnicas pendentes (fora de design)

Itens registrados como riscos conhecidos na v0.1.0, para resolver na
mesma versão:

-   **Reuso de refresh token:** hoje a reutilização só falha. Passar a
    revogar toda a família de sessões ao detectar reuso, com teste e
    registro de auditoria.
-   **Auditoria de dependências:** acompanhar a correção do `lru`
    (via async-graphql) e a troca do `chrono`, se viável, e remover as
    exceções de `.cargo/audit.toml` quando o sqlx permitir.
-   **PWA leve:** manifesto e cache dos assets estáticos (sem cachear
    mídia assinada), para instalar o leitor no celular.
-   **Release v0.2.0:** CHANGELOG, checklist de release, tag e imagens.

**Commit:** `chore: resolve known risks and release v0.2.0`

## 5. Processo de validação por fase

1.  Capturas "antes" e "depois" em 390, 768 e 1366px, nos temas claro e
    escuro, anexadas à descrição do commit ou PR.
2.  Regressão visual (Fase 1 em diante): as capturas de referência são
    atualizadas conscientemente, nunca de forma automática.
3.  `scripts/check.sh`, E2E e axe verdes.
4.  Verificação manual da CSP no stack de produção local
    (sem violações no console).

## 6. Fora de escopo

-   Mudanças de modelo de dados que não sejam necessárias às telas
    (exceto o estado de leitura por capítulo, se faltar).
-   Comentários, avaliações e recursos sociais.
-   Aplicativo nativo.

## 7. Decisões a confirmar antes da Fase 1

  -----------------------------------------------------------------------
  Decisão                  Proposta                 Alternativa
  ------------------------ ------------------------ ---------------------
  Cor de destaque da marca Manter o magenta atual   Nova paleta definida
                           (`#c2255c`), refinado    em conjunto
                           para o tema escuro

  Fontes                   Títulos com personalidade Uma única fonte
                           + texto neutro, via       neutra
                           `@fontsource`

  Ícones                   Lucide (SVG,              Heroicons, Tabler
                           tree-shaking)

  Primitivos acessíveis    Reka UI (headless, Vue)   Componentes 100%
                                                     próprios

  Tema padrão do leitor    Escuro                   Seguir o sistema
  -----------------------------------------------------------------------
