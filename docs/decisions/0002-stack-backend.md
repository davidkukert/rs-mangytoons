# 0002 — Backend Rust + Axum + async-graphql

## Contexto
Precisamos de uma API única, tipada, eficiente e com bom suporte a
autorização por campo, paginação e upload.

## Decisão
- **Axum 0.8** como servidor HTTP e middleware (tower/tower-http).
- **async-graphql 7** para schema code-first, DataLoaders, limites de
  profundidade/complexidade e upload multipart.
- **Tokio** como runtime; **tracing** para logs estruturados.
- Tokens de sessão **opacos** (não JWT), guardados como hash SHA-256 no
  banco, permitindo revogação imediata. Senhas com **Argon2id**.
- Rate limiting em memória por processo no MVP; Redis fica como evolução
  quando houver mais de uma réplica (ver ADR futura).

## Consequências
- Cada requisição autenticada consulta a sessão no banco (custo baixo,
  indexado) em troca de invalidação imediata.
- Com várias réplicas o rate limit em memória fica por instância — limitação
  documentada.
