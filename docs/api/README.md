# API GraphQL

- Endpoint: `POST /graphql` (JSON ou multipart para upload). Apenas uma operação
  por requisição (lotes não são aceitos).
- `GET /graphql` abre o GraphiQL quando a introspecção está habilitada
  (`GRAPHQL_INTROSPECTION=true`, nunca em produção).
- Schema completo: [`schema.graphql`](schema.graphql) — gerado por
  `cargo run -p api -- export-schema > docs/api/schema.graphql`. Um teste falha se o
  arquivo estiver desatualizado, garantindo que o contrato documentado acompanhe o código.
- Toda resposta HTTP traz `x-request-id`; o mesmo valor aparece em `extensions.requestId`
  dos erros e nos logs.

## Autenticação

`Authorization: Bearer <accessToken>`. Requisições sem token são anônimas. Detalhes,
permissões e limites em [`auth.md`](auth.md).

## Erros

Formato padrão GraphQL, sempre com `extensions.code`:

| Código | Quando |
|--------|--------|
| `BAD_USER_INPUT` | Entrada inválida. `extensions.fields` lista `{ field, message }`. |
| `UNAUTHENTICATED` | Operação exige login (ou token expirado). |
| `FORBIDDEN` | Usuário autenticado sem a permissão necessária. |
| `NOT_FOUND` | Recurso inexistente ou invisível para o usuário. |
| `CONFLICT` | Duplicidade (slug, número de capítulo...) ou estado incompatível. |
| `RATE_LIMITED` | Limite de tentativas; `extensions.retryAfter` em segundos. |
| `INTERNAL_SERVER_ERROR` | Falha inesperada; detalhes apenas nos logs. |
| `GRAPHQL_VALIDATION_FAILED` | Erro de sintaxe, campo inexistente, tipo inválido, limites. |

```json
{
  "data": { "work": null },
  "errors": [{
    "message": "Invalid input",
    "path": ["work"],
    "extensions": {
      "code": "BAD_USER_INPUT",
      "fields": [{ "field": "id", "message": "invalid id" }],
      "requestId": "0b6c2a51-..."
    }
  }]
}
```

## Paginação

Listas extensas usam cursor (keyset). Argumentos `first` (1–100, padrão 20) e `after`
(cursor opaco). Resposta:

```graphql
type WorkConnection { nodes: [Work!]! pageInfo: PageInfo! totalCount: Int! }
type PageInfo { hasNextPage: Boolean! endCursor: String }
```

O cursor codifica a ordenação usada; reutilizá-lo com outra ordenação gera
`BAD_USER_INPUT`.

## Limites

| Limite | Valor |
|--------|-------|
| Profundidade da query | 15 |
| Complexidade | 2000 (listas paginadas multiplicam pelo `first`) |
| Corpo JSON | 1 MiB |
| Itens em filtros de lista | 10–20 por campo |
| Busca textual | 200 caracteres |

## Exemplos

```graphql
# Catálogo público com filtros combinados
query Catalog($after: String) {
  works(
    filter: { search: "dragão", types: [MANHUA], statuses: [COMPLETED] }
    sort: POPULAR
    first: 20
    after: $after
  ) {
    totalCount
    pageInfo { hasNextPage endCursor }
    nodes { id slug title type status genres { name } authors { name } }
  }
}

# Detalhes por slug
query { work(slug: "jardim-de-neon") { title synopsis readingDirection tags { name } } }

# Taxonomias
query { genres { id slug name } categories { id slug name } }

# Saúde
query { health { status version database } }
```
