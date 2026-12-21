# Mangytoons — plataforma de mangás, manhuas e manhwas

Plataforma para **gerenciar, catalogar e ler** mangás, manhuas, manhwas e obras
similares. O repositório é um monorepo com aplicações independentes:

| Aplicação | Caminho | Tecnologia | Papel |
|-----------|---------|------------|-------|
| API | `apps/api` | Rust, Axum, async-graphql, SQLx | Única porta de entrada para dados e mídia |
| Leitor | `apps/reader-web` | Nuxt + TypeScript | Descoberta, biblioteca e leitura |
| Painel | `apps/admin-web` | Nuxt + TypeScript | Operação do catálogo, usuários e auditoria |

Bibliotecas internas do backend ficam em `crates/` (`domain`, `application`,
`infrastructure`, `graphql`). Os frontends **não** importam código Rust e **não**
acessam banco ou storage: falam apenas com a API GraphQL.

Leia [`docs/architecture/overview.md`](docs/architecture/overview.md) para a visão
geral e [`docs/decisions/`](docs/decisions) para as decisões registradas (ADRs).
O plano completo está em [`plano-desenvolvimento.md`](plano-desenvolvimento.md).

## Pré-requisitos

- Rust estável (1.85+) com `rustfmt` e `clippy`
- Node.js 22+ e npm 10+
- Docker com Docker Compose v2

## Primeiros passos

```bash
cp .env.example .env          # ajuste senhas/portas locais
```

As instruções para subir infraestrutura, API e frontends são adicionadas a
este README conforme as fases do plano são concluídas.

## Estrutura

```text
apps/          aplicações executáveis (api, reader-web, admin-web)
crates/        bibliotecas Rust internas do backend
migrations/    migrações PostgreSQL (SQLx)
docs/          arquitetura, ADRs e documentação da API
scripts/       scripts de desenvolvimento
compose.yaml   infraestrutura local
```

## Convenções

Ver [`docs/conventions.md`](docs/conventions.md) (nomes, formatação, lint e commits).
