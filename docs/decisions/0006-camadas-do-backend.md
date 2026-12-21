# 0006 — Camadas do backend e dependências

## Contexto
O plano separa domínio, aplicação, infraestrutura e GraphQL. Inversão de
dependência completa (traits para cada repositório) dobraria o código sem
ganho imediato, já que os testes usam PostgreSQL real.

## Decisão
Arquitetura em camadas:

```text
api ─▶ graphql ─▶ application ─▶ infrastructure ─▶ domain
                         └──────────────────────────▶ domain
```

- `domain` não tem I/O. Os tipos podem derivar `sqlx::FromRow`/`sqlx::Type`
  somente atrás da feature `sqlx`.
- `infrastructure` expõe repositórios concretos (funções sobre executor SQLx)
  e traits apenas onde há implementações alternativas reais: storage
  (`ObjectStorage`: S3 e memória) e e-mail (`Mailer`: arquivo e memória).
- `application` concentra casos de uso, autorização (`Actor::require`),
  transações e auditoria.
- `graphql` apenas converte tipos e chama casos de uso.

## Consequências
- Casos de uso são testados por testes de integração com banco real.
- Trocar o banco exigiria reescrever `infrastructure`, aceitável para o MVP.
