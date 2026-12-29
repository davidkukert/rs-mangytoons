# Mangytoons — plataforma de mangás, manhuas e manhwas

Plataforma para **gerenciar, catalogar e ler** mangás, manhuas, manhwas e obras
similares. O repositório é um monorepo com aplicações independentes:

| Aplicação | Caminho | Tecnologia | Papel |
|-----------|---------|------------|-------|
| API | `apps/api` | Rust, Axum, async-graphql, SQLx | Única porta de entrada para dados e mídia |
| Leitor | `apps/reader-web` | Nuxt + TypeScript | Descoberta, biblioteca e leitura |
| Aplicativo Android | `apps/reader-android` | Capacitor + Kotlin | O leitor no celular, com push e leitura offline. Já usado num celular de verdade; o push funciona a partir da **0.7.2** |
| Painel | `apps/admin-web` | Nuxt + TypeScript | Operação do catálogo, usuários e auditoria |

Bibliotecas internas do backend ficam em `crates/` (`domain`, `application`,
`infrastructure`, `graphql`). Os frontends **não** importam código Rust e **não**
acessam banco ou storage: falam apenas com a API GraphQL.

Leia [`docs/architecture/overview.md`](docs/architecture/overview.md) para a visão
geral e [`docs/decisions/`](docs/decisions) para as decisões registradas (ADRs).
O plano completo está em [`plano-desenvolvimento.md`](plano-desenvolvimento.md);
o redesenho, em [`plano-melhorias.md`](plano-melhorias.md), e o guia visual, em
[`docs/frontend/design-system.md`](docs/frontend/design-system.md).

## Telas

Capturas com o conteúdo fictício do `api seed` (capas e páginas geradas).

| Leitor: início (tema escuro) | Leitor: página da obra |
|---|---|
| ![Início do leitor com obra em destaque e novos capítulos](docs/images/leitor-inicio.png) | ![Página da obra com capa, sinopse e capítulos](docs/images/leitor-obra.png) |

| Catálogo no celular | Leitura vertical no celular |
|---|---|
| ![Catálogo com filtros e capas em grade, no celular](docs/images/leitor-celular.png) | ![Visualizador de capítulo com barra superior e progresso](docs/images/leitor-capitulo.png) |

| Painel: início | Painel: edição da obra |
|---|---|
| ![Painel administrativo com indicadores e gráfico de leitores](docs/images/painel-inicio.png) | ![Formulário da obra em seções com pré-visualização](docs/images/painel-obra.png) |

## Pré-requisitos

- Rust estável (1.98+) com `rustfmt` e `clippy`
- `nasm`, para compilar o leitor de AVIF (`sudo apt install nasm`)
- Node.js 22+ e npm 10+
- Docker com Docker Compose v2

## Primeiros passos

Os scripts em `scripts/` são Bash (no Windows, use o Git Bash).

```bash
cp .env.example .env          # ajuste senhas/portas locais
scripts/dev-infra.sh up       # PostgreSQL (:55432) e storage S3 RustFS (:59000)
scripts/dev-api.sh seed       # migrações, dados fictícios, conta admin (senha exibida uma vez)
                              # e imagens de exemplo geradas (capas e páginas) no storage
scripts/dev-api.sh            # API em http://localhost:8787
scripts/dev-reader.sh         # leitor em http://localhost:3000
scripts/dev-admin.sh          # painel em http://localhost:3001
```

Endpoints da API:

| Rota | Uso |
|------|-----|
| `GET /health` | liveness (processo ativo) |
| `GET /ready` | readiness (banco e storage acessíveis) |
| `POST /graphql` | API GraphQL ([documentação](docs/api/README.md)) |
| `GET /graphql` | GraphiQL (somente desenvolvimento) |
| `GET /metrics` | métricas Prometheus (`METRICS_TOKEN`; ver [API](docs/api/README.md#métricas)) |

Leitor: [`docs/frontend/reader.md`](docs/frontend/reader.md). Painel:
[`docs/frontend/admin.md`](docs/frontend/admin.md). Aplicativo Android:
[`docs/frontend/android.md`](docs/frontend/android.md).

Comandos da API: `serve` (padrão; com `--migrate`, aplica as migrações antes), `migrate`, `migrate-down [versão]` (fora de
produção), `seed` (fora de produção), `generate-push-key` e
`generate-two-factor-key` (chaves para o arquivo de ambiente), `reset-two-factor EMAIL`
(desliga as duas etapas de uma conta), `media-gc [dias]` (remove do storage mídias
excluídas há mais de N dias, com as cópias reduzidas) e `media-variants` (gera as
cópias reduzidas das capas enviadas antes da 0.2). Modelo de dados em
[`docs/architecture/data-model.md`](docs/architecture/data-model.md).

Os testes de integração usam o PostgreSQL do compose: cada teste cria um banco
temporário (`#[sqlx::test]`), por isso `DATABASE_URL` precisa estar definido
(`scripts/check.sh` carrega o `.env`).

Verificações antes de fechar uma fase: `scripts/check.sh` (fmt, clippy,
testes Rust, lint/typecheck/testes dos frontends, `git diff --check`). Ela avisa quando
`target/` passa de 15 GB: `cargo clean --workspace` apaga o que se acumulou e mantém as
bibliotecas externas compiladas.

Qualidade:

- **CI:** [`.github/workflows/ci.yml`](.github/workflows/ci.yml) executa:
  - Rust: fmt, clippy, testes, esquema GraphQL atualizado e `cargo audit`;
  - frontends: lint, typecheck, testes, build e `npm audit`;
  - E2E com Playwright e axe;
  - aplicativo Android: build, lint e abertura num emulador;
  - carga leve.
- **E2E e acessibilidade:** [`e2e/`](e2e/README.md).
- **Carga:** `node scripts/load-test.mjs`, com resultados em
  [`docs/operations/performance.md`](docs/operations/performance.md).
- **Segurança** (revisão, limites e riscos conhecidos):
  [`docs/security.md`](docs/security.md).


## Estrutura

```text
apps/          aplicações executáveis (api, reader-web, reader-android, admin-web)
packages/      código compartilhado pelos frontends: web-core (TypeScript) e ui (design system)
e2e/           testes end-to-end e de acessibilidade (Playwright)
crates/        bibliotecas Rust internas do backend
migrations/    migrações PostgreSQL (SQLx)
docs/          arquitetura, ADRs e documentação da API
scripts/       scripts de desenvolvimento e teste de carga
deploy/        produção e staging: compose, proxy (Caddy), imagens web, backups, alertas
compose.yaml   infraestrutura local
```

## Produção

Versão atual: **0.12.3** (ver [`CHANGELOG.md`](CHANGELOG.md)).

- **Imagens:** uma por aplicação (`api`, `reader`, `admin`), publicadas pelo
  workflow `release.yml` em tags `vX.Y.Z`. Cada uma é implantada e revertida
  independentemente.
- **Stack:** [`deploy/compose.yaml`](deploy/compose.yaml), com:
  - Caddy (HTTPS automático, HSTS);
  - migrações em um job separado, antes da API;
  - PostgreSQL e storage auto-hospedados ou gerenciados;
  - Prometheus com alertas.
- **Procedimentos:** [`docs/operations/deploy.md`](docs/operations/deploy.md)
  (deploy, rollback, backups, teste de restauração, recuperação, observabilidade)
  e o [checklist de release](docs/operations/release-checklist.md).

## Convenções

Ver [`docs/conventions.md`](docs/conventions.md) (nomes, formatação, lint e commits).
