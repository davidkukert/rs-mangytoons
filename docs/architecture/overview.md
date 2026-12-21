# Arquitetura — visão geral

```text
┌──────────────┐   GraphQL (HTTPS)   ┌──────────────────────────────┐
│ reader-web   │ ──────────────────▶ │ apps/api (Axum)              │
│ (Nuxt SPA)   │                     │  ├─ crates/graphql           │──▶ PostgreSQL
└──────────────┘                     │  ├─ crates/application       │
┌──────────────┐   GraphQL (HTTPS)   │  ├─ crates/infrastructure    │──▶ S3 (mídia)
│ admin-web    │ ──────────────────▶ │  └─ crates/domain            │
│ (Nuxt SPA)   │                     └──────────────────────────────┘
└──────────────┘
        ▲  imagens via URLs assinadas e temporárias emitidas pela API
        └───────────────────────────────────────────── S3
```

## Aplicações

- **API (`apps/api`)** — binário Axum. Carrega e valida configuração, monta o
  servidor HTTP (CORS, request ID, tracing, limites, headers de segurança),
  expõe `/health`, `/ready` e `/graphql`, e executa migrações/seed via
  subcomandos. É a **única** aplicação com credenciais de banco e storage.
- **Leitor (`apps/reader-web`)** — SPA Nuxt para catálogo, busca, detalhes,
  biblioteca, favoritos, histórico e o visualizador de capítulos.
- **Painel (`apps/admin-web`)** — SPA Nuxt separada, com build e deploy
  próprios, que só exibe funções permitidas às permissões do operador.

Os dois frontends consomem **o mesmo schema GraphQL**. A diferença entre eles
é apenas de interface: toda decisão de autorização acontece no backend.

## Camadas do backend

| Crate | Responsabilidade | Depende de |
|-------|------------------|------------|
| `domain` | Entidades, enums, validações e regras puras (sem I/O) | — |
| `infrastructure` | PostgreSQL (SQLx), storage S3, mailer, migrações | `domain` |
| `application` | Casos de uso: autorização, regras, transações, auditoria | `domain`, `infrastructure` |
| `graphql` | Schema, tipos, inputs, resolvers finos, DataLoaders, erros | `application`, `domain` |
| `apps/api` | Composição: config, HTTP, middleware, bootstrap | todos |

Regras:

1. Resolvers validam entrada, chamam um caso de uso e convertem o resultado.
2. Regras de negócio e verificações de permissão ficam em `application`.
3. Toda operação administrativa grava um registro em `audit_logs` na mesma
   transação da alteração.
4. Exclusão é lógica (`deleted_at`) por padrão; remoção física exige
   permissão específica e também é auditada.
5. Mídia é armazenada no S3; o banco guarda apenas metadados e a chave do
   objeto. Os clientes recebem URLs assinadas com expiração.

## Fluxos principais

- **Autenticação**: `login` devolve access token (curto) e refresh token
  (longo), ambos opacos e armazenados apenas como hash. `refreshToken`
  rotaciona o par. `logout` revoga a sessão.
- **Leitura**: o leitor consulta `chapter(id)` e recebe páginas com URLs
  assinadas; o progresso é enviado com `updateReadingProgress`, que é
  idempotente e resolve conflitos por "última escrita do cliente vence".
- **Upload**: o painel envia arquivos à API (GraphQL multipart). A API valida
  tipo real (magic bytes), tamanho e dimensões antes de gravar no S3.
