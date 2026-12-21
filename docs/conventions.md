# Convenções

## Nomes

- **Rust**: `snake_case` para módulos/funções, `PascalCase` para tipos,
  `SCREAMING_SNAKE_CASE` para constantes. Crates com nomes curtos
  (`domain`, `application`, ...).
- **SQL**: tabelas no plural em `snake_case` (`works`, `reading_progress`),
  chaves primárias `id UUID`, chaves estrangeiras `<entidade>_id`, datas
  `*_at TIMESTAMPTZ` (sempre UTC). Índices `idx_<tabela>_<colunas>`.
- **GraphQL**: tipos em `PascalCase`, campos e argumentos em `camelCase`,
  enums em `SCREAMING_SNAKE_CASE`, inputs com sufixo `Input`, payloads de
  mutation retornam o objeto alterado.
- **TypeScript/Vue**: componentes `PascalCase.vue`, composables `useXxx.ts`,
  páginas em `kebab-case` seguindo as rotas do Nuxt.
- **Permissões**: `recurso.acao` (`works.manage`, `audit.read`).

## Formatação e lint

| Escopo | Formatação | Lint |
|--------|------------|------|
| Rust | `cargo fmt --all` | `cargo clippy --workspace --all-targets -- -D warnings` |
| Frontends | `npm run lint:fix` (ESLint Stylistic via `@nuxt/eslint`) | `npm run lint`, `npm run typecheck` |
| Geral | `.editorconfig` (LF, UTF-8, newline final) | `git diff --check` |

## Commits

Conventional Commits, em inglês, no imperativo:

- `chore:` estrutura, ferramentas, infraestrutura
- `feat:` funcionalidade nova
- `test:` testes e endurecimento de qualidade
- `docs:` documentação isolada

O plano exige **exatamente um commit por fase**. Antes do commit: formatar,
rodar lint e testes aplicáveis, revisar `git status` e o diff completo.

## Segredos

Somente `.env.example` é versionado, com valores fictícios. Tokens, senhas e
hashes nunca são registrados em logs nem expostos pela API.
