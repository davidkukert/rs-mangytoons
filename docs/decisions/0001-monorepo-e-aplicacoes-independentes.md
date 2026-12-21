# 0001 — Monorepo com aplicações independentes

## Contexto
O produto tem três aplicações (API, leitor, painel) que evoluem juntas, mas
precisam ser implantadas e escaladas separadamente.

## Decisão
Um único repositório com `apps/` (executáveis) e `crates/` (bibliotecas Rust).
Cada aplicação tem dependências e build próprios: workspace Cargo para o
backend e um `package.json` independente para cada frontend (sem workspace
npm compartilhado). Frontends nunca importam código do backend.

## Consequências
- Mudanças de contrato (schema GraphQL + clientes) podem ir no mesmo commit.
- Cada app gera sua própria imagem Docker.
- Dependências dos frontends são duplicadas, o que é aceitável pelo isolamento.
