# Plano de desenvolvimento --- plataforma de mangás, manhuas e manhwas

## 1. Objetivo

Construir uma plataforma para **gerenciar, catalogar e ler mangás,
manhuas, manhwas e obras similares**, com arquitetura dividida em
aplicações independentes:

-   **Backend:** API GraphQL desenvolvida em Rust.
-   **Frontend do leitor:** aplicação independente para descoberta,
    biblioteca e leitura.
-   **Frontend administrativo:** painel independente para gerenciamento
    de conteúdo, usuários e configurações.
-   **Banco de dados e armazenamento:** serviços compartilhados pelo
    backend, sem acoplamento direto dos frontends à infraestrutura.

O leitor e o painel administrativo devem consumir a mesma API GraphQL,
respeitando permissões e operações disponíveis para cada perfil.

> Este plano considera um repositório único (monorepo) para facilitar o
> desenvolvimento, mas mantém frontend, painel e backend em
> projetos/pacotes separados, com dependências e processos de build
> independentes.

## 2. Decisões técnicas propostas

As tecnologias abaixo formam uma proposta inicial. Podem ser
substituídas antes da implementação, mas as responsabilidades e os
contratos entre as aplicações devem continuar separados.

  -----------------------------------------------------------------------
  Camada                  Tecnologia proposta     Responsabilidade
  ----------------------- ----------------------- -----------------------
  Backend                 Rust + Axum             Servidor HTTP,
                                                  middleware e integração
                                                  da aplicação

  GraphQL                 async-graphql           Schema, queries,
                                                  mutations,
                                                  subscriptions e
                                                  validação

  Persistência            PostgreSQL + SQLx       Dados relacionais e
                                                  consultas assíncronas

  Migrações               SQLx Migrate            Versionamento do schema
                                                  do banco

  Cache/filas             Redis (quando           Cache, rate limiting e
                          necessário)             tarefas assíncronas

  Frontend leitor         Nuxt + TypeScript       Experiência de
                                                  descoberta, biblioteca
                                                  e leitura

  Frontend administrativo Nuxt + TypeScript       Operação e
                                                  administração da
                                                  plataforma

  Imagens                 Armazenamento S3        Capas, páginas e
                          compatível              arquivos de mídia

  Testes                  cargo test, testes de   Qualidade e prevenção
                          integração e testes E2E de regressões

  Ambiente local          Docker Compose          Banco, cache e serviços
                                                  auxiliares
  -----------------------------------------------------------------------

### 2.1. Organização do repositório

``` text
manga-platform/
├── apps/
│   ├── api/                    # Backend Rust + Axum + GraphQL
│   ├── reader-web/             # Frontend do leitor
│   └── admin-web/              # Painel administrativo
├── crates/
│   ├── domain/                 # Entidades e regras de domínio
│   ├── application/            # Casos de uso e serviços
│   ├── infrastructure/         # Banco, storage, cache e integrações
│   └── graphql/                # Schema, resolvers, guards e tipos GraphQL
├── migrations/                 # Migrações do PostgreSQL
├── docs/
│   ├── architecture/
│   ├── decisions/
│   └── api/
├── scripts/
├── compose.yaml
├── .env.example
└── README.md
```

A separação em `apps/` representa aplicações executáveis independentes.
Os crates em `crates/` são bibliotecas internas reutilizáveis pelo
backend. Os frontends não devem importar código Rust nem acessar o banco
diretamente.

### 2.2. Regras arquiteturais

1.  O backend é a única camada autorizada a acessar o banco de dados e o
    armazenamento privado.
2.  O frontend do leitor e o painel administrativo comunicam-se
    exclusivamente com a API.
3.  Regras de negócio ficam na camada de domínio/aplicação, não dentro
    dos resolvers GraphQL.
4.  Resolvers devem ser finos: validar a entrada, chamar um caso de uso
    e converter o resultado.
5.  Autenticação identifica o usuário; autorização verifica se ele pode
    executar a operação.
6.  Operações administrativas devem gerar registros de auditoria.
7.  Imagens e páginas devem ser servidas por URLs controladas, assinadas
    ou temporárias quando privadas.
8.  O schema GraphQL deve ser documentado e evoluir sem quebrar clientes
    existentes.
9.  Todas as fases abaixo terminam em **um único commit**. Não criar
    commits intermediários dentro de uma fase.

## 3. Escopo funcional

### 3.1. Aplicação do leitor

-   Cadastro, login, logout e recuperação de acesso.
-   Perfil e preferências do usuário.
-   Página inicial com obras recentes, populares e atualizadas.
-   Catálogo de mangás, manhuas, manhwas e formatos similares.
-   Busca por título, autor, artista, gênero, tag e status.
-   Filtros, ordenação e paginação.
-   Página de detalhes da obra, sinopse, capa, informações e lista de
    capítulos.
-   Leitor com modos vertical, horizontal e por página.
-   Direção de leitura RTL/LTR.
-   Zoom, ajuste à tela, tela cheia, rotação e controles de
    visualização.
-   Temas claro, escuro e sépia; ajustes de brilho quando suportados
    pelo dispositivo.
-   Pré-carregamento de páginas e navegação entre capítulos.
-   Salvamento automático da última página e do progresso.
-   Histórico de leitura, favoritos e biblioteca pessoal.
-   Notificações de novos capítulos e atualizações.
-   Continuação da leitura e recomendações básicas.
-   Download/offline e sincronização, em fase posterior e conforme
    viabilidade técnica.
-   Estatísticas pessoais de leitura.

### 3.2. Painel administrativo

-   Dashboard com indicadores e atividade recente.
-   Cadastro, edição, publicação, arquivamento e exclusão lógica de
    obras.
-   Gerenciamento de volumes, capítulos, páginas, capas e metadados.
-   Ordenação e reordenação de capítulos e páginas.
-   Gerenciamento de gêneros, categorias, tags, autores e artistas.
-   Gerenciamento de usuários, status de conta e sessões.
-   Cargos e permissões granulares.
-   Moderação de comentários/denúncias, caso comentários sejam incluídos
    no produto.
-   Gerenciamento de fontes e integrações autorizadas.
-   Rotinas de atualização e importação de conteúdo autorizado.
-   Notificações e comunicados.
-   Relatórios e estatísticas.
-   Configurações gerais da plataforma.
-   Logs de auditoria, histórico de alterações e recuperação de itens.
-   Ações em massa com confirmação e registro de operador.

**Requisito administrativo importante:** priorizar exclusão lógica (soft
delete), histórico/recuperação, ações em massa seguras e auditoria
completa. A remoção física deve ser restrita e controlada.

### 3.3. Funcionalidades fora do primeiro MVP

Para evitar que o projeto fique grande demais antes de existir uma
versão utilizável, deixar para etapas futuras:

-   Aplicativos nativos para Android/iOS.
-   Recomendações personalizadas avançadas com machine learning.
-   Comentários, avaliações e recursos sociais completos.
-   Download offline com sincronização complexa entre dispositivos.
-   Importação automatizada de múltiplas fontes.
-   Assinaturas, pagamentos e monetização.
-   Sistema avançado de moderação e denúncias.

Todo conteúdo deve ser próprio, licenciado ou disponibilizado com
autorização. O sistema de fontes deve respeitar permissões, termos de
uso e direitos autorais.

------------------------------------------------------------------------

# 4. Fases de desenvolvimento

Cada fase representa uma unidade de entrega. **Ao concluir uma fase,
criar exatamente um commit**, contendo todas as alterações daquela fase.
Não criar commits de "WIP", "ajuste" ou "correção" dentro da mesma fase;
corrigir antes de fechar o commit. Se uma fase falhar na validação,
continuar trabalhando sem criar o commit até ficar pronta.

## Fase 01 --- Fundação do repositório e documentação

**Objetivo:** criar a estrutura inicial e registrar as decisões que
orientarão o desenvolvimento.

**Atividades** - Criar o monorepo e os diretórios `apps/`, `crates/`,
`migrations/`, `docs/` e `scripts/`. - Adicionar `.gitignore`,
`.editorconfig` e `.env.example`. - Criar README com visão geral,
pré-requisitos e instruções iniciais. - Documentar a arquitetura e a
separação entre leitor, painel e API. - Registrar decisões técnicas
(ADRs), incluindo stack, banco e estratégia de mídia. - Definir
convenções de nomes, formatação, lint e padrão de commits.

**Critérios de conclusão** - Estrutura de diretórios criada. -
Documentação explica como as aplicações se relacionam. - Nenhum segredo
ou arquivo de ambiente real versionado.

**Commit único**

``` text
chore: initialize project structure and architecture docs
```

## Fase 02 --- Ambiente local e esqueleto das aplicações

**Objetivo:** garantir que todos os componentes possam ser iniciados
localmente.

**Atividades** - Criar o projeto Rust da API. - Criar os projetos
independentes `reader-web` e `admin-web`. - Configurar Docker Compose
para PostgreSQL e, se já necessário, Redis. - Implementar carregamento e
validação de variáveis de ambiente. - Adicionar endpoints HTTP básicos
de health/readiness. - Criar scripts documentados para iniciar cada
aplicação. - Configurar formatação e lint: `cargo fmt`, `cargo clippy` e
ferramentas equivalentes dos frontends.

**Critérios de conclusão** - API compila e inicia. - Os dois frontends
iniciam separadamente. - Serviços de infraestrutura sobem pelo ambiente
local. - Health check responde corretamente.

**Commit único**

``` text
chore: bootstrap api frontend apps and local environment
```

## Fase 03 --- Domínio, banco de dados e migrações iniciais

**Objetivo:** definir a base de dados e as entidades centrais do
produto.

**Atividades** - Criar os crates `domain`, `application` e
`infrastructure`. - Configurar pool PostgreSQL com SQLx. - Configurar
execução de migrações. - Modelar entidades e relações iniciais: - User,
Role e Permission. - Work (obra), Author, Artist. - Genre, Category e
Tag. - Volume e Chapter. - Page/Media metadata. - UserLibrary, Favorite
e ReadingProgress. - Definir IDs (UUID), datas UTC, índices, constraints
e campos de auditoria. - Definir estratégia de exclusão lógica para
entidades administrativas. - Criar dados mínimos de
desenvolvimento/seed, sem credenciais reais.

**Critérios de conclusão** - Migrações aplicam e revertem conforme
estratégia adotada. - Relações e constraints essenciais estão cobertas
por testes. - Backend conecta ao PostgreSQL por configuração externa.

**Commit único**

``` text
feat: add core domain models and database migrations
```

## Fase 04 --- Base da API GraphQL

**Objetivo:** disponibilizar uma API GraphQL funcional, organizada e
testável.

**Atividades** - Integrar async-graphql ao servidor Axum. - Criar
endpoint GraphQL e habilitar introspection conforme ambiente. -
Organizar schema, contextos, tipos, inputs, errors e resolvers. -
Implementar tratamento padronizado de erros. - Configurar paginação
(preferencialmente cursor-based para listas extensas). - Definir limites
de profundidade/custo de queries e limites de tamanho. - Adicionar
logging estruturado e correlation/request ID. - Documentar o schema e
exemplos de operações. - Criar testes de schema e de integração.

**Queries/mutations iniciais** - `health` - `me` - `work(id)` -
`works(filter, pagination)` - `genres` - `categories`

**Critérios de conclusão** - Consultas GraphQL retornam dados de
teste. - Erros possuem formato consistente. - Paginação e limites
básicos estão testados.

**Commit único**

``` text
feat: implement graphql api foundation
```

## Fase 05 --- Autenticação, contas e autorização

**Objetivo:** proteger a API e implementar o ciclo de vida das contas.

**Atividades** - Cadastro, login, logout e renovação de sessão/token. -
Hash seguro de senha com algoritmo apropriado (nunca armazenar senha em
texto puro). - Implementar recuperação de senha por fluxo com token de
uso único e expiração. - Implementar autenticação no contexto GraphQL. -
Criar guards/middlewares para usuário autenticado. - Implementar roles e
permissões granulares. - Definir políticas para operações públicas, de
usuário e administrativas. - Implementar rate limiting para login e
operações sensíveis. - Registrar eventos de segurança relevantes.

**Critérios de conclusão** - Fluxos de autenticação cobertos por
testes. - Usuário sem permissão não executa mutations protegidas. -
Tokens e segredos não aparecem em logs. - Sessões podem ser invalidadas
conforme a estratégia escolhida.

**Commit único**

``` text
feat: add authentication accounts and authorization
```

## Fase 06 --- Catálogo e gerenciamento de obras

**Objetivo:** implementar o núcleo de descoberta e manutenção do
catálogo.

**Atividades** - CRUD de obras, autores, artistas, gêneros, categorias e
tags. - Gerenciar status da obra (em andamento, concluída, pausada,
cancelada etc.). - Implementar sinopse, títulos alternativos, idioma,
origem e metadados. - Criar busca textual e filtros combináveis. -
Implementar ordenação e paginação. - Disponibilizar queries públicas de
catálogo. - Criar mutations administrativas protegidas. - Implementar
soft delete, restauração e auditoria das alterações. - Validar
duplicidade e consistência dos dados.

**Critérios de conclusão** - Leitor consulta catálogo sem permissão
administrativa. - Apenas usuários autorizados alteram o catálogo. -
Busca, filtros e paginação possuem testes. - Alterações administrativas
ficam auditadas.

**Commit único**

``` text
feat: implement catalog and work management
```

## Fase 07 --- Volumes, capítulos, páginas e armazenamento de mídia

**Objetivo:** permitir organizar e entregar o conteúdo necessário para
leitura.

**Atividades** - CRUD de volumes e capítulos. - Ordenação de capítulos e
páginas. - Upload de capas e imagens por fluxo seguro. - Integrar
armazenamento S3 compatível (ou serviço equivalente). - Guardar no banco
apenas metadados e referências dos arquivos. - Validar formato, tamanho,
dimensões e tipo real do arquivo. - Criar URLs de acesso controladas,
com expiração quando aplicável. - Implementar operações em lote para
páginas. - Criar exclusão lógica, restauração e auditoria. - Evitar
expor credenciais do storage ao frontend.

**Critérios de conclusão** - Administrador autorizado cadastra obra,
capítulo e páginas. - Leitor autorizado obtém metadados e URLs de
mídia. - Uploads inválidos são rejeitados. - Arquivos não ficam
dependentes do filesystem local da API.

**Commit único**

``` text
feat: add chapter page and media management
```

## Fase 08 --- Biblioteca, favoritos e progresso de leitura

**Objetivo:** implementar a experiência persistente do usuário.

**Atividades** - Adicionar/remover obras da biblioteca pessoal. -
Favoritar obras. - Registrar histórico de leitura. - Salvar capítulo
atual, página atual e data da última leitura. - Sincronizar progresso
entre dispositivos. - Criar queries de biblioteca, favoritos e
histórico. - Criar mutations idempotentes para atualização do
progresso. - Tratar conflitos de atualizações concorrentes. -
Disponibilizar estatísticas básicas de leitura.

**Critérios de conclusão** - Progresso persiste após logout/login. -
Atualizações repetidas não corrompem o progresso. - Usuários não acessam
bibliotecas de outras contas. - Testes cobrem sincronização e
autorização.

**Commit único**

``` text
feat: implement user library favorites and reading progress
```

## Fase 09 --- Frontend do leitor

**Objetivo:** entregar a primeira experiência utilizável de leitura.

**Atividades** - Configurar cliente GraphQL e gerenciamento de sessão. -
Criar páginas de início, catálogo, busca e detalhes da obra. - Criar
telas de login, cadastro e perfil. - Criar biblioteca, favoritos e
histórico. - Implementar visualizador de capítulos. - Suportar leitura
vertical, horizontal e por página. - Suportar RTL/LTR. - Implementar
zoom, ajuste à tela, tela cheia e navegação entre páginas. - Criar temas
claro, escuro e sépia. - Salvar progresso automaticamente com debounce e
tratamento de falhas. - Pré-carregar páginas próximas sem baixar o
capítulo inteiro desnecessariamente. - Criar estados de carregamento,
vazio, erro e indisponibilidade. - Tornar a interface responsiva e
acessível.

**Critérios de conclusão** - Usuário consegue entrar, encontrar uma obra
e ler um capítulo. - Progresso é persistido e recuperado. - Controles
essenciais funcionam em desktop e dispositivos móveis. - Frontend não
acessa diretamente o banco ou storage privado.

**Commit único**

``` text
feat: build reader frontend and reading experience
```

## Fase 10 --- Painel administrativo

**Objetivo:** permitir operação do catálogo sem intervenção direta no
banco.

**Atividades** - Criar autenticação e controle de acesso
administrativo. - Implementar dashboard com indicadores essenciais. -
Criar telas de gerenciamento de obras, autores, artistas e taxonomias. -
Criar telas de volumes, capítulos, páginas e upload de mídia. -
Implementar gerenciamento de usuários, cargos e permissões. -
Implementar soft delete, restauração e ações em massa. - Exibir
histórico e auditoria de alterações. - Criar filtros, busca, paginação e
confirmações para ações destrutivas. - Tratar erros da API e feedback de
operações.

**Critérios de conclusão** - Administrador autorizado gerencia o
conteúdo pela interface. - Operadores veem somente funções permitidas. -
Ações sensíveis exigem confirmação e são auditadas. - O painel funciona
como aplicação independente.

**Commit único**

``` text
feat: build administration dashboard
```

## Fase 11 --- Qualidade, segurança e desempenho

**Objetivo:** preparar a plataforma para uso real e reduzir riscos
operacionais.

**Atividades** - Aumentar cobertura de testes unitários, integração e
E2E. - Testar autorização em todas as operações administrativas. -
Revisar queries N+1 e usar DataLoader/batching quando necessário. -
Definir índices com base nas consultas reais. - Configurar cache
seletivo e invalidação segura. - Configurar limites de query GraphQL,
timeout e rate limiting. - Validar uploads e proteger endpoints de
mídia. - Revisar CORS, cookies, CSRF (quando aplicável), headers e
gestão de segredos. - Adicionar métricas, logs estruturados e tracing. -
Executar testes de carga nos fluxos de catálogo e leitura. - Verificar
acessibilidade e responsividade. - Configurar CI para format, lint,
testes e build.

**Critérios de conclusão** - Pipeline de CI executa verificações
automaticamente. - Fluxos críticos possuem testes automatizados. -
Problemas de segurança conhecidos foram corrigidos ou documentados. -
Gargalos relevantes foram medidos e tratados.

**Commit único**

``` text
test: harden security performance and automated quality checks
```

## Fase 12 --- Deploy, observabilidade e primeira versão

**Objetivo:** publicar uma versão inicial reproduzível e monitorável.

**Atividades** - Criar imagens Docker de produção para API e
frontends. - Separar configurações de desenvolvimento, staging e
produção. - Configurar proxy reverso, HTTPS e domínios. - Configurar
PostgreSQL gerenciado ou persistente, backups e teste de restauração. -
Configurar storage de mídia e política de backup. - Criar processo
seguro para executar migrações no deploy. - Configurar health checks,
logs, métricas e alertas. - Documentar deploy, rollback e recuperação. -
Executar checklist de release e smoke tests. - Publicar a primeira
versão MVP.

**Critérios de conclusão** - Aplicações podem ser implantadas
independentemente. - HTTPS e variáveis de ambiente estão configurados. -
Backups e restauração foram testados. - Deploy e rollback estão
documentados. - Fluxo completo de login, catálogo e leitura funciona em
produção.

**Commit único**

``` text
chore: prepare production deployment and initial release
```

## 5. Contrato GraphQL --- organização sugerida

O schema deve ser organizado por domínio, evitando um arquivo
monolítico. Sugestão de módulos:

  -------------------------------------------------------------------------
  Módulo                  Queries principais      Mutations principais
  ----------------------- ----------------------- -------------------------
  Auth                    `me`, `sessions`        `register`, `login`,
                                                  `logout`, `refreshToken`,
                                                  `requestPasswordReset`,
                                                  `resetPassword`

  Users                   `user`, `users` (admin) `updateProfile`,
                                                  `updateUserStatus`
                                                  (admin)

  Catalog                 `work`, `works`,        `createWork`,
                          `genres`, `categories`, `updateWork`,
                          `tags`                  `archiveWork`,
                                                  `restoreWork`

  Chapters                `chapters`, `chapter`,  `createChapter`,
                          `chapterPages`          `updateChapter`,
                                                  `reorderChapters`,
                                                  `deleteChapter`

  Media                   metadados de mídia      `createUpload`,
                                                  `completeUpload`,
                                                  `deleteMedia`

  Library                 `myLibrary`,            `addToLibrary`,
                          `myFavorites`,          `removeFromLibrary`,
                          `readingHistory`        `addFavorite`,
                                                  `removeFavorite`

  Progress                `readingProgress`       `updateReadingProgress`

  Admin                   `adminDashboard`,       mutations administrativas
                          `auditLogs`, `roles`,   específicas
                          `permissions`
  -------------------------------------------------------------------------

Os nomes são uma referência de organização, não um contrato fechado.
Antes de implementar cada módulo, documentar tipos, campos obrigatórios,
validações, erros, autorização e exemplos de operações.

### 5.1. Convenções GraphQL

-   Usar `ID` para identificadores expostos pela API.
-   Usar inputs específicos para mutations; evitar aceitar entidades
    inteiras como entrada.
-   Padronizar paginação e filtros.
-   Padronizar erros de validação, autenticação, autorização, conflito e
    recurso não encontrado.
-   Não expor campos internos, hashes de senha, tokens ou dados
    sensíveis.
-   Evitar mutations genéricas que permitam alterar campos arbitrários.
-   Considerar subscriptions apenas quando houver necessidade real de
    atualização em tempo real.
-   Versionar mudanças incompatíveis por estratégia documentada,
    evitando quebrar os clientes.

## 6. Estratégia de testes

### Backend

-   **Unitários:** regras de domínio, validações e casos de uso.
-   **Integração:** PostgreSQL real de teste, migrações, repositórios e
    resolvers.
-   **GraphQL:** queries, mutations, erros, paginação e autorização.
-   **Segurança:** acesso indevido, escalonamento de privilégios, rate
    limiting e validação de uploads.

### Frontend

-   **Unitários:** componentes, composables e funções utilitárias.
-   **Integração:** páginas e comunicação com GraphQL.
-   **E2E:** login, busca, abrir obra, ler capítulo, salvar progresso e
    fluxos administrativos.

### Regras de qualidade por fase

-   Não fechar o commit da fase com testes quebrados.
-   Executar formatadores e linters antes do commit.
-   Atualizar documentação quando uma decisão ou contrato mudar.
-   Não esconder testes instáveis; corrigir ou registrar claramente a
    limitação.

## 7. Regras de commits

A exigência do projeto é **um commit por fase**.

1.  Desenvolver todas as tarefas da fase.
2.  Executar testes, lint e formatação aplicáveis.
3.  Revisar `git status` e o diff completo.
4.  Atualizar documentação da fase, se necessário.
5.  Criar um único commit com a mensagem indicada.
6.  Só então iniciar a fase seguinte.

Exemplo de fluxo:

``` bash
git status
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
git diff --check
git diff
git add .
git commit -m "feat: implement graphql api foundation"
```

Os comandos devem ser adaptados ao estágio do projeto e às ferramentas
dos frontends. Não executar comandos que ainda não se aplicam à fase.

### Convenção

-   `chore`: estrutura, ferramentas e infraestrutura.
-   `feat`: funcionalidade nova.
-   `test`: testes e endurecimento de qualidade.
-   `docs`: documentação isolada, se uma fase futura for exclusivamente
    documental.

Não criar um commit extra para cada correção pequena: acumular as
correções da fase e fechar tudo no commit único.

## 8. Definição de MVP

O MVP estará pronto quando um usuário puder:

1.  Criar uma conta e autenticar-se.
2.  Explorar e pesquisar o catálogo.
3.  Abrir a página de uma obra e visualizar seus capítulos.
4.  Ler um capítulo com os controles essenciais.
5.  Retomar a leitura do ponto salvo.
6.  Gerenciar biblioteca e favoritos.

E quando um administrador autorizado puder:

1.  Entrar no painel administrativo.
2.  Criar e editar obras.
3.  Cadastrar volumes, capítulos e páginas.
4.  Gerenciar usuários e permissões essenciais.
5.  Consultar o histórico de alterações.

## 9. Evolução após o MVP

Depois de validar o MVP, priorizar as evoluções com base no uso real:

-   Notificações configuráveis de novos capítulos.
-   Download offline e sincronização robusta.
-   Estatísticas detalhadas e recomendações.
-   Comentários, avaliações e moderação.
-   Importação de fontes autorizadas e rotinas de atualização.
-   Aplicativos móveis.
-   Recursos de monetização, se fizerem sentido para o produto.

## 10. Checklist de encerramento de cada fase

-   [ ] Todas as atividades da fase foram concluídas ou explicitamente
    adiadas.
-   [ ] Critérios de conclusão foram verificados.
-   [ ] Testes aplicáveis passaram.
-   [ ] Formatação e lint passaram.
-   [ ] Documentação foi atualizada.
-   [ ] Não há segredos, arquivos temporários ou dados pessoais no diff.
-   [ ] O diff foi revisado.
-   [ ] Foi criado exatamente um commit para a fase.
