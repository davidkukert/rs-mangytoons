# 0003 — PostgreSQL + SQLx com migrações reversíveis

## Contexto
O domínio é relacional (obras, capítulos, taxonomias, usuários, permissões).

## Decisão
- PostgreSQL 16. IDs `UUID` (v7 gerados pela aplicação, ordenáveis no tempo),
  datas `TIMESTAMPTZ` em UTC.
- SQLx com consultas em tempo de execução (`query_as`), sem necessidade de
  banco no momento da compilação.
- Migrações SQLx **reversíveis** (`*.up.sql` / `*.down.sql`) em `migrations/`,
  embutidas no binário e executadas por `api migrate`.
- Busca textual com `pg_trgm` sobre uma coluna `search_text` normalizada.
- Testes de integração com `#[sqlx::test]`: cada teste recebe um banco
  temporário com as migrações aplicadas.

## Consequências
- Erros de SQL aparecem em testes, não na compilação; a cobertura de testes
  de integração é obrigatória para repositórios.
