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
| Upload multipart | `MEDIA_MAX_FILE_BYTES` por arquivo (20 MiB), `MAX_UPLOAD_REQUEST_BYTES` por requisição (256 MiB), até 200 arquivos |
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

## Catálogo (administração)

Exigem permissões (`works.manage`, `works.publish`, `taxonomy.manage`, `content.purge`).
Toda alteração gera um registro em `auditLogs` com o diff `{ campo: { before, after } }`.

| Operação | Mutation | Permissão |
|----------|----------|-----------|
| Criar obra (rascunho) | `createWork(input)` | `works.manage` |
| Editar (parcial) | `updateWork(id, input)` | `works.manage` |
| Publicar / despublicar | `publishWork(id)` / `unpublishWork(id)` | `works.publish` |
| Arquivar | `archiveWork(id)` | `works.manage` |
| Lixeira / restaurar | `deleteWork(id)` / `restoreWork(id)` | `works.manage` |
| Remoção física (apenas da lixeira) | `purgeWork(id)` | `content.purge` |
| Em massa (até 100) | `bulkWorkAction(ids, action)` | conforme a ação |
| Gêneros, categorias, tags | `createTerm/updateTerm/deleteTerm/restoreTerm(kind, ...)` | `taxonomy.manage` |
| Autores/artistas | `createCreator/updateCreator/deleteCreator/restoreCreator` | `taxonomy.manage` |

Regras de consistência: slug único entre itens não excluídos (gerado do título quando
omitido); IDs de gêneros/tags/criadores precisam existir e não estar excluídos; obra
excluída precisa ser restaurada antes de editar; restaurar falha com `CONFLICT` se o
slug foi reutilizado. `bulkWorkAction` retorna sucesso/falha por item.

```graphql
mutation {
  createWork(input: {
    title: "Estrela Cadente", type: MANHWA, readingDirection: VERTICAL,
    genreIds: ["..."], authorIds: ["..."]
  }) { id slug publicationStatus }
}
mutation($id: ID!) { updateWork(id: $id, input: { releaseYear: null, tagIds: [] }) { id } }
mutation($ids: [ID!]!) { bulkWorkAction(ids: $ids, action: ARCHIVE) { succeeded failed { id code message } } }
query { works(filter: { onlyDeleted: true, publicationStatuses: [DRAFT, PUBLISHED, ARCHIVED] }) { nodes { id title deletedAt } } }
query { auditLogs(filter: { entityType: "work" }, first: 20) { nodes { action changes createdAt actor { username } } } }
```
```

## Capítulos, páginas e mídia

Leitura pública: `work { chapters(first, after, descending) { nodes { ... } } }` lista
capítulos publicados de obras publicadas em ordem de leitura (`position`); `chapter(id)`
retorna `null` quando o capítulo não é visível. Cada capítulo expõe `pages { number image { url width height } }`,
`previous`/`next` e `work`. A obra expõe `cover`, `latestChapter`, `chapterCount` e `volumes`.

As URLs de imagem são **assinadas e temporárias** (S3 SigV4). Elas valem por pelo menos
`MEDIA_URL_TTL_SECONDS` e permanecem idênticas dentro de uma janela de TTL/2, o que permite
cache no navegador/CDN. Não armazene URLs: consulte novamente quando expirarem.

| Operação | Mutation | Permissão |
|----------|----------|-----------|
| Volumes | `createVolume/updateVolume/deleteVolume/restoreVolume` | `chapters.manage` |
| Criar capítulo (rascunho, no fim da ordem) | `createChapter(workId, input)` | `chapters.manage` |
| Editar | `updateChapter(id, input)` (`volumeId: null` desvincula) | `chapters.manage` |
| Publicar / despublicar (exige páginas) | `publishChapter(id)` / `unpublishChapter(id)` | `works.publish` |
| Lixeira / restaurar | `deleteChapter(id)` / `restoreChapter(id)` | `chapters.manage` |
| Reordenar (lista completa) | `reorderChapters(workId, chapterIds)` | `chapters.manage` |
| Enviar páginas (anexa em ordem) | `uploadPages(chapterId, files)` | `chapters.manage` + `media.upload` |
| Reordenar / remover páginas | `reorderPages(chapterId, pageIds)` / `deletePages(chapterId, pageIds)` | `chapters.manage` |
| Capa | `setWorkCover(workId, file)` / `removeWorkCover(workId)` | `works.manage` + `media.upload` |

Listar rascunhos e excluídos: `chapters(includeHidden: true)` (exige `chapters.manage`).
Número de capítulo é único por obra e idioma (`CONFLICT` em duplicidade) e pode ser
fracionário (`10.5`).

### Uploads

Seguem a [GraphQL multipart request spec](https://github.com/jaydenseric/graphql-multipart-request-spec):
campos `operations`, `map` e um campo por arquivo. Requisições multipart só são aceitas de
usuários autenticados com `media.upload` (senão `403 FORBIDDEN` antes de ler o corpo).

- Tipos aceitos: JPEG, PNG, WebP e GIF, detectados pela **assinatura do arquivo**, nunca
  pelo nome ou `Content-Type` informado (SVG/HTML são rejeitados).
- Dimensões entre 16 e 32 000 px por lado e no máximo 120 MP.
- Validação tudo-ou-nada: se qualquer arquivo for inválido nada é gravado e o erro
  `BAD_USER_INPUT` indica `fields: [{ field: "files.<índice>", message }]`.
- Arquivo ou requisição acima do limite: HTTP 413 `PAYLOAD_TOO_LARGE`.
- Chaves no storage: `works/<obra>/chapters/<capítulo>/<mídia>.<ext>` e
  `works/<obra>/cover/<mídia>.<ext>`; o banco guarda tamanho, dimensões e SHA-256.
- Páginas/capas removidas são marcadas como excluídas; `api media-gc [DIAS]` apaga do
  storage as mídias excluídas há mais de `DIAS` (padrão 7) e não referenciadas.

```bash
curl http://127.0.0.1:8787/graphql \
  -H "Authorization: Bearer $TOKEN" \
  -F operations='{"query":"mutation($c: ID!, $f: [Upload!]!) { uploadPages(chapterId: $c, files: $f) { number } }","variables":{"c":"<id>","f":[null,null]}}' \
  -F map='{"0":["variables.f.0"],"1":["variables.f.1"]}' \
  -F 0=@001.png -F 1=@002.png
```
