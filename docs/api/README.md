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
| `TWO_FACTOR_REQUIRED` | Senha certa; falta o código da segunda etapa (veja [auth.md](auth.md)). |
| `FORBIDDEN` | Usuário autenticado sem a permissão necessária. |
| `NOT_FOUND` | Recurso inexistente ou invisível para o usuário. |
| `CONFLICT` | Duplicidade (slug, número de capítulo...) ou estado incompatível. |
| `RATE_LIMITED` | Limite de tentativas; `extensions.retryAfter` em segundos. |
| `UPLOAD_TOO_SLOW` | As imagens de um envio demoram demais para converter. Nada foi guardado: envie menos por vez. |
| `TIMEOUT` | A requisição passou do tempo (HTTP 408). Uma mudança pode ter sido feita: confira antes de repetir. |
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
| Requisições por IP em `/graphql` | `RATE_LIMIT_PER_MINUTE` (600/min); excedente recebe **429** com `Retry-After` e `extensions.code = "RATE_LIMITED"` |
| Tempo por requisição | 30 s; no upload multipart, veja [Uploads](#uploads) |

Respostas não devem ser guardadas em cache (`Cache-Control: no-store`): incluem dados
do usuário e URLs assinadas. Detalhes de segurança e cabeçalhos em
[`docs/security.md`](../security.md).

## Métricas

`GET /metrics` expõe métricas no formato Prometheus:

- `http_requests_total{route,status}` e `http_request_duration_seconds{route}`
  (histograma);
- `graphql_operations_total`, `graphql_operations_with_errors_total` e
  `http_rate_limited_total`;
- `scheduled_chapters_published_total`, `scheduled_publication_failures_total` e
  `scheduled_publication_last_run_timestamp_seconds` (tarefa de publicação agendada);
- `db_pool_connections{state}`, `mangytoons_uptime_seconds` e `mangytoons_build_info`.

Exige `Authorization: Bearer <METRICS_TOKEN>` quando o token está configurado. Sem
token, o endpoint só existe fora de produção.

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
| Autores/artistas (consultas `creators`, `creator`) | `createCreator/updateCreator/deleteCreator/restoreCreator` | `taxonomy.manage` |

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
| Agendar ou reagendar (rascunho com páginas, data futura) / cancelar | `scheduleChapter(id, at)` / `unscheduleChapter(id)` | `works.publish` |
| Lixeira / restaurar | `deleteChapter(id)` / `restoreChapter(id)` | `chapters.manage` |
| Reordenar (lista completa) | `reorderChapters(workId, chapterIds)` | `chapters.manage` |
| Enviar páginas (anexa em ordem) | `uploadPages(chapterId, files)` | `chapters.manage` + `media.upload` |
| Enviar páginas sem risco de duplicar numa repetição (`CONFLICT` se a contagem não bater) | `uploadPages(chapterId, files, expectedPageCount)` | `chapters.manage` + `media.upload` |
| Reordenar / remover páginas | `reorderPages(chapterId, pageIds)` / `deletePages(chapterId, pageIds)` | `chapters.manage` |
| Capa | `setWorkCover(workId, file)` / `removeWorkCover(workId)` | `works.manage` + `media.upload` |

Um capítulo agendado continua `DRAFT`, com `scheduledAt` preenchido, até a tarefa
periódica da API publicá-lo (a cada 30 s; os atrasados saem quando a API volta).
Publicar à mão ou mandar para a lixeira cancela o agendamento. A última página de um
capítulo agendado não pode ser removida (`CONFLICT`).

Com `showSchedule` ligado na obra (começa desligado), os leitores veem as próximas datas:
`releaseCalendar(days)` traz os capítulos dos próximos dias (1 a 31), e
`Work.nextRelease`, o próximo da obra. Só saem o número e a data, nunca o título, as
páginas ou o ID do rascunho. `freeAt` é a data para todos, quando assinantes leem antes.

Listar rascunhos e excluídos: `chapters(includeHidden: true)` (exige `chapters.manage`).
Número de capítulo é único por obra e idioma (`CONFLICT` em duplicidade) e pode ser
fracionário (`10.5`).

### Uploads

Seguem a [GraphQL multipart request spec](https://github.com/jaydenseric/graphql-multipart-request-spec):
campos `operations`, `map` e um campo por arquivo. Requisições multipart só são aceitas de
usuários autenticados com `media.upload` (senão `403 FORBIDDEN` antes de ler o corpo).

- Tipos aceitos: JPEG, PNG, WebP, GIF, AVIF, TIFF e BMP, detectados pela **assinatura do arquivo**, nunca
  pelo nome ou `Content-Type` informado (SVG/HTML são rejeitados).
- Dimensões entre 16 e 32 000 px por lado e no máximo 120 MP.
- **Conversão:** tudo é guardado em WebP (qualidade 90), e o arquivo enviado não fica. A resposta só vem
  depois; envie poucos por vez (o painel manda até 10). Passados `UPLOAD_CONVERT_SECS` (60) segundos de
  conversão, o envio é recusado com `UPLOAD_TOO_SLOW` e nada é guardado; uma imagem sozinha nunca é recusada
  por isso. A rotação da câmera e o perfil de cor são aplicados
  à imagem. JPEG, PNG e GIF ficam como vieram quando são animados, passam de 16 383 px num lado ou de 64 MP,
  ou quando o WebP seria mais pesado. AVIF, TIFF e BMP altos demais para WebP viram JPEG; grandes demais
  para converter são recusados. WebP não é refeito.
- **Tempo:** o envio dos arquivos pode levar o que a conexão precisar, até 30 minutos, e só é encerrado se
  ficar 60 s sem chegar nada. Depois do último byte, a resposta sai em até 95 s.
- Validação tudo-ou-nada: se qualquer arquivo for inválido nada é gravado e o erro
  `BAD_USER_INPUT` indica `fields: [{ field: "files.<índice>", message }]`.
- Arquivo ou requisição acima do limite: HTTP 413 `PAYLOAD_TOO_LARGE`.
- Chaves no storage: `works/<obra>/chapters/<capítulo>/<mídia>.<ext>` e
  `works/<obra>/cover/<mídia>.<ext>`; o banco guarda tamanho, dimensões e SHA-256.
- Páginas/capas removidas são marcadas como excluídas. Uma vez por dia, a API apaga do
  storage as excluídas há mais de `MEDIA_GC_DAYS` dias (padrão 7; `0` desliga) e não
  referenciadas, junto com as cópias reduzidas. `api media-gc [DIAS]` faz o mesmo na hora.
- Capas ganham cópias JPEG reduzidas no envio (160, 320 e 640 px de largura, só as
  menores que o original), em `works/<obra>/cover/<mídia>-w<largura>.jpg`.
  `Image.variants { url width height }` as lista; use com
  `srcset`. Se a geração falhar, a capa é salva só com o original (fica no log).
  `api media-variants` gera as cópias das capas e páginas antigas; pode ser interrompido
  e rodado de novo.
- Páginas ganham cópias WebP de 720 e 1080 px segundos **depois** do envio, uma por vez
  (`media.copies_state`), só quando têm no máximo 85% do peso do original. Páginas animadas
  ficam só com o original. `GET /downloads/{capítulo}/{página}?width=720` devolve a menor
  cópia com pelo menos essa largura, ou o original.

```bash
curl http://127.0.0.1:8787/graphql \
  -H "Authorization: Bearer $TOKEN" \
  -F operations='{"query":"mutation($c: ID!, $f: [Upload!]!) { uploadPages(chapterId: $c, files: $f) { number } }","variables":{"c":"<id>","f":[null,null]}}' \
  -F map='{"0":["variables.f.0"],"1":["variables.f.1"]}' \
  -F 0=@001.png -F 1=@002.png
```

## Listas dos leitores

Uma lista nasce privada: para as outras pessoas, também da equipe, responde como se não
existisse. Só quem criou muda a lista.

| Operação | Observações |
|---|---|
| `myLists` / `myListsWith(workId)` | até 50 listas, mudadas por último primeiro / ids das que têm a obra |
| `readingList(id)` | `works(first, after)` na ordem escolhida; obras fora do catálogo somem e voltam ao mesmo lugar |
| `saveList(id, title, description)` / `deleteList(id)` | sem `id`, cria |
| `setWorkInList(listId, workId, present)` | põe no fim ou tira; repetir não muda nada; até 200 obras |
| `reorderList(id, workIds)` | as obras citadas vêm primeiro, nesta ordem; as outras ficam depois |
| `setListPublic(id, public)` | com palavra proibida no nome ou na descrição, `state` fica `IN_REVIEW` até a aprovação; editar uma pública segue a mesma regra. Suspensos: `FORBIDDEN`; listas desligadas no site: `CONFLICT` |
| `reportList(id, reason)` | uma vez por pessoa e versão do texto; a lista continua no ar |
| `listQueue(status)` / `pendingListCount` | à espera de aprovação ou denunciadas (`PENDING`), ou ocultas (`HIDDEN`); com `comments.moderate` |
| `moderateList(id, version, decision)` | `APPROVE`, `REFUSE` (só antes de publicar), `HIDE`, `RESTORE`; `CONFLICT` se o texto mudou. Quem criou recebe um aviso; com `comments.moderate` |
| `publicLists(search, workId, sort)` | públicas e com obras; `sort`: `RECENT` (padrão, pela primeira publicação) ou `MOST_LIKED`; a busca ignora maiúsculas e acentos |
| `setListLiked(id, liked)` / `myLikedLists` | listas de outras pessoas; as que deixam de ser públicas somem das curtidas |
| `publicListsEnabled` / `setPublicListsEnabled(enabled)` | listas públicas no site todo; mudar exige `comments.moderate` |

### Listas em grupo

| Operação | Observações |
|----------|------------|
| `createListInvite(id)` / `cancelListInvite(id)` | só quem criou a lista. O link vale por 7 dias; um novo cancela o anterior. O código só aparece na resposta: o banco guarda o hash |
| `listInvitation(token)` / `joinList(token)` | o que é o convite, sem entrar na conta; entrar na lista (até 20 pessoas além de quem criou) |
| `mySharedLists` / `ReadingList.canEdit` / `ReadingList.members` | participantes adicionam, removem e ordenam obras; o resto continua só com quem criou. `members` é `null` para quem está de fora |
| `removeListMember(id)` | quem criou remove alguém, ou a pessoa sai. As obras ficam. Bloquear alguém também tira a pessoa da lista |
| `setListComments(id, enabled)` | comentários da lista; nada é apagado |

`comments`, `commentSpace` e `addComment` recebem `chapterId` ou `listId`, um dos
dois. As regras e a moderação são as mesmas; enquanto a lista não é pública, os
comentários dela ficam guardados.

### Perfis públicos

O perfil tem um id próprio e nunca mostra e-mail, nome de usuário ou histórico.

| Operação | Observações |
|----------|------------|
| `myProfile` / `saveProfile(input)` | desligado até a pessoa ligar; ela escolhe texto (300 caracteres), listas e data de entrada. Com palavra proibida no nome ou no texto, fica `IN_REVIEW`; mudar o nome de exibição passa pela mesma verificação |
| `profile(id)` | `null` se não for público ou se a pessoa bloqueou quem pede. O id vem em `ReadingList.ownerProfileId` e `Comment.authorProfileId` |
| `setFollowing(profileId, following)` / `myFollowing` | quem segue recebe `NEW_LIST` uma vez por lista, quando ela é publicada e tem obras |
| `setBlocked(person, blocked)` / `myBlocks` / `unblock(id)` | `person` é um perfil, um comentário ou uma lista. Quem foi bloqueado não abre o perfil, não segue e não responde aos comentários de quem bloqueou, e não é avisado. Os comentários dele vêm com `blocked` |
| `reportProfile(id, reason)` | uma denúncia por pessoa e versão do texto |
| `profileQueue(status)` / `pendingProfileCount` / `moderateProfile(id, version, decision)` | como nas listas, com `comments.moderate` |

## Biblioteca, favoritos e progresso

Dados pessoais do usuário autenticado. Não há argumento de usuário: todas as operações
usam a conta do token, então não é possível ler ou alterar a biblioteca de outra conta.
Sem token: `UNAUTHENTICATED`. Obras/capítulos que deixam de ser públicos somem das listas.

| Consulta | Descrição |
|----------|-----------|
| `myLibrary(status, sort, first, after)` | entradas da biblioteca; `sort`: `UPDATED_DESC` (padrão, mudadas por último primeiro), `LATEST_CHAPTER` ou `TITLE_ASC` |
| `myFavorites(first, after)` | favoritos |
| `myReadingHistory(workId, first, after)` | capítulos lidos, por última leitura |
| `continueReading(limit)` | obras em andamento com capítulo/página atuais |
| `myReadingStats` | capítulos iniciados/concluídos, páginas, dias ativos (30 d), contagem por status |
| `recommendations(limit)` | "Para você": obras parecidas com as lidas, guardadas ou favoritas, cada uma com a obra que motivou (`because`, `wasRead`). Obras abandonadas não contam, e obras adultas só aparecem para quem já tem alguma. Vazia sem login ou com a opção desligada |
| `recommendedWorks(limit)` | a versão antiga, sem o motivo, mantida para aplicativos anteriores à 0.7; populares para anônimos |
| `work { viewer { inLibrary libraryStatus isFavorite progress { ... } } favoriteCount }` | estado do usuário na obra |
| `chapter { readState { pageNumber completed lastReadAt } }` | estado do usuário no capítulo |

Mutations idempotentes: `setLibraryStatus(workId, status)`, `removeFromLibrary(workId)`,
`addFavorite(workId)`, `removeFavorite(workId)`, `resetReadingProgress(workId)`,
`clearReadingHistory(workId?)`, `setRecommendations(enabled)` (vale para a conta; `me { recommendationsEnabled }`).

### Avaliações

| Operação | Observação |
|----------|------------|
| `rateWork(workId, score)` | nota de 1 a 10; uma por conta, a última vale. A primeira nota exige um capítulo da obra lido até o fim (`CONFLICT` sem isso) |
| `removeRating(workId)` | idempotente |
| `Work.ratingAverage` / `ratingCount` | a média é `null` com menos de 5 notas |
| `Work.viewer { rating canRate }` | nota do próprio usuário e se ele pode avaliar |
| `works(sort: TOP_RATED)` | obras com menos de 5 notas ficam por último |
| `workInsights(workId)` | painel, com `dashboard.read`: leitores, biblioteca, distribuição das notas e, por capítulo publicado, quem abriu, terminou e parou (sem ler há mais de 14 dias e com capítulos por ler) |

### Vitrine

| Operação | Observação |
|----------|------------|
| `featuredWorks(limit)` | destaques escolhidos que o leitor pode abrir; sem nenhum, as obras mais populares |
| `collections(first, workId)` / `collection(id, slug)` | coleções publicadas e com obras (`workId`: só as que têm a obra); `works(first)` na ordem escolhida |
| `announcements` | avisos no ar agora |
| `featuredSelection`, `collections(includeHidden: true)`, `announcements(all: true)` | tudo, inclusive rascunhos e obras não publicadas |
| `setFeaturedWorks(workIds)` | substitui os destaques (até 10); lista vazia volta ao automático |
| `copyListToCollection(listId)` | coleção nova, em rascunho, com as primeiras 100 obras de uma lista pública e crédito (`credit`) a quem a criou |
| `saveCollection(id, input)` / `deleteCollection(id)` / `reorderCollections(ids)` | sem `id`, cria; até 50 coleções de 100 obras |
| `saveAnnouncement(id, input)` / `deleteAnnouncement(id)` | o link é um caminho do site ou `https://`; sem fim, fica até ser encerrado |

As quatro últimas linhas exigem `showcase.manage`.

### Comentários

| Operação | Observação |
|----------|------------|
| `commentSpace(chapterId)` | se os comentários estão ligados, quantos há e se quem pede está suspenso |
| `comments(chapterId)` / `commentReplies(commentId)` | mais novos primeiro / respostas em ordem; ocultos e excluídos só aparecem, sem texto, se tiverem respostas |
| `comment(id)` | um comentário à vista, ou `null` |
| `addComment` / `editComment` / `deleteComment` | texto puro, até 1000 caracteres. `CONFLICT` onde estão desligados, `FORBIDDEN` para quem está suspenso. Até 10 envios a cada 5 minutos |
| `reportComment(id, reason)` | uma denúncia por pessoa; o comentário entra na fila |
| `commentQueue(status)` / `pendingCommentCount` | fila (`PENDING`) ou ocultos (`HIDDEN`), com denúncias e palavras encontradas (`comments.moderate`) |
| `moderateComment(id, version, action)` | `KEEP`, `MARK_SPOILER`, `HIDE`, `RESTORE` ou `DELETE`; `CONFLICT` se o autor editou depois de `version` |
| `commentSettings`, `addBannedWord`, `removeBannedWord` | palavras inteiras ou expressões, sem diferenciar maiúsculas e acentos; valem para textos novos e edições |
| `suspendCommenter(userId, days, reason)` / `unsuspendCommenter` | sem `days`, até alguém liberar; moderadores não podem ser suspensos |
| `workCommentsEnabled(workId)` | se estão ligados na obra (a opção do site vale por cima); `comments.moderate` |
| `setCommentsEnabled(workId, enabled)` | sem `workId`, vale para o site todo; as obras desligadas vêm em `commentSettings.disabledWorks` |

### Relatos de problemas

| Operação | Observação |
|----------|------------|
| `reportProblem(input)` | capítulo, tipo e página opcional; `OTHER` exige `details`. Repetir um relato aberto só o atualiza. Até 20 por hora por conta |
| `reportQueue(status, first, after)` | capítulos com relatos no estado pedido, o último relatado primeiro (`reports.manage`) |
| `setReportStatus(ids, status)` | resolve, recusa ou reabre até 100; devolve quantos mudaram (`reports.manage`) |
| `openReportCount` | relatos abertos, para o menu (`reports.manage`) |
| `Notification.kind` | `NEW_CHAPTER`, `REPORT_RESOLVED`, `COMMENT_REPLY` (com `commentId`, o comentário respondido, e `actor`), `NEW_LIST`, `ACCESS_ENDING`, `LIST_*` ou `PROFILE_*` |

### Notificações

Na **primeira** publicação de um capítulo, imediata ou agendada, a mesma transação
cria um aviso para cada usuário com a obra em `READING` ou nos favoritos que não a
silenciou. Obra ainda não pública não avisa ninguém, e republicar não avisa de
novo. Avisos de capítulos despublicados ou excluídos somem da lista e da contagem.

| Operação | Observação |
|----------|------------|
| `myNotifications(first, after)` | do mais novo para o mais antigo; `readAt` nulo = não lido; guardados por 90 dias |
| `unreadNotificationCount` | consulta leve, para o contador |
| `markNotificationsRead(ids)` | até 100 ids; os de outra conta são ignorados |
| `markAllNotificationsRead` | todos os do usuário |
| `notificationPreferences` / `setNotificationPreference(topic, channel, enabled)` | o que cada pessoa quer receber, por assunto (`NEW_CHAPTER`, `COMMENT_REPLY`, `NEW_LIST`, `ACCESS_ENDING`) e canal (`BELL`, `PUSH`, `EMAIL`); só o sino vem ligado; vale para avisos novos |
| `setWorkMuted(workId, muted)` | silencia ou volta a avisar; estado em `Work.viewer.notificationsMuted` |

| `deliveryOptions` | chave pública do push (nula: desligado no site), se esta sessão recebe push, e se há e-mail e o endereço foi confirmado |
| `savePushBrowser(input)` / `removePushBrowser` | o navegador desta sessão; só endereços dos serviços de push conhecidos. Acaba junto com a sessão |
| `sendEmailConfirmation` / `confirmEmail(token)` | link para o endereço da conta; trocar o endereço exige confirmar de novo. Confirmar não exige login |
| `unsubscribeEmails(token)` | o link do resumo, sem login |
| `deliveryOverview` / `deliveryProblems` / `retryDelivery(id)` / `sendTestEmail` | envios dos últimos 7 dias, com `deliveries.manage`; os erros não mostram endereços |

Push e e-mail saem de uma fila (`deliveries`), lida a cada 10 s; várias instâncias da
API não repetem envios. Uma falha passageira é tentada cinco vezes, com intervalos
crescentes. Antes de enviar, a API confere de novo se o aviso ainda vale: não foi
lido, não foi ocultado e a pessoa ainda o quer.

`updateReadingProgress` também marca como lido o aviso do capítulo.

### Assinaturas

O acesso é por período, pago com Pix. Com a renovação ligada, a API prepara o próximo
pedido 5 dias antes do fim e avisa (`ACCESS_ENDING`); a pessoa confirma o pagamento.
Débito automático de verdade (Pix Automático) exige que quem recebe tenha CNPJ.

| Operação | Observação |
|----------|------------|
| `offer` | planos à venda, prazo para desistir, dados de quem vende e se o pagamento é simulado; pública |
| `siteParts` | o que está ligado: `sales` (assinaturas, moedas e capítulos pagos) e `donations`; e se o servidor tem como cobrar; pública |
| `startDonation(amountCents)` | sem conta, de 100 a 100000; devolve `reference` e o `url` da página de pagamento, para abrir num quadro |
| `donationPaid(reference)` | pergunta ao LivePix se chegou; pública |
| `mySubscription` | até quando vai o acesso, renovação e pedidos |
| `buy(planId, renew, acceptsTerms)` | cria o pedido e devolve `checkoutUrl`; repetir com um pedido igual em aberto devolve o mesmo |
| `buyCoins(packageId, acceptsTerms)` | o mesmo, para um pacote de moedas |
| `myCoins` / `myCoinEntries` | saldo e compras / extrato |
| `unlockChapter(id, coins)` | libera um capítulo para sempre; `coins` é o preço que a pessoa viu, e um preço diferente recusa com `CONFLICT` |
| `checkOrder(id)` | pergunta ao provedor, para quem volta do pagamento |
| `setRenewal(planId)` | nulo desliga |
| `regretOrder(id)` | até 7 dias depois do pagamento: devolve tudo e encerra o acesso da compra |
| `Chapter.freeAt` / `Chapter.locked` | quando fica grátis para todos; `locked`: quem pergunta ainda não pode ler, e `pages` vem vazio |
| `billingSettings`, `plans`, `billingTotals`, `sales`, `courtesies`, `paidChapters(workId)`, `coinPackages`, `readerCoins(username)`, `mostOpenedChapters` | consultas do painel; `billing.manage`, como as mutações abaixo, todas com auditoria |
| `saveBillingSettings(input)` / `savePlan(input)` | dados de quem vende, vendas e doações ligadas ou não. Com as vendas desligadas, nenhum capítulo é pago / criar ou mudar um plano |
| `refundOrder(id, reason)` | devolve tudo e encerra o acesso da compra |
| `grantCourtesy(username, days, note)` / `endCourtesy(id)` | acesso sem compra |
| `setPaidChapters(workId, input)` | `input: { days, coins, authorized }`: `days` nulo, sem data para ficar grátis; `coins` nulo, só assinantes; exige confirmar a autorização do titular. `input` nulo desliga |
| `holdChapters(workId, chapterIds)` | torna pagos capítulos já publicados; quem já tinha começado um deles continua lendo |
| `saveCoinPackage(input)` / `adjustCoins(username, coins, note)` | pacotes à venda / dar ou, com número negativo, retirar moedas |
| `freeChapter(id)` | libera um capítulo para todos agora |

O provedor avisa em `POST /payments/notice`, com assinatura conferida. O aviso só diz
qual pagamento mudou: situação, valor e pedido são sempre lidos do provedor. A cada 30 s
a API também confere pedidos abertos e devoluções, então um aviso perdido não perde a
venda. Pagamento repetido, com valor diferente ou de conta excluída é devolvido.

### Direitos autorais

| Operação | Observação |
|----------|------------|
| `sitePage(page)` | texto de uma página pública e quando mudou; pública |
| `saveSitePage(page, body)` | `pages.manage`; sem `body`, volta o original. Toda versão fica guardada, e `offer.termsVersion` acompanha os termos |
| `claimCopyright(input)` | sem conta; envia o link que confirma o e-mail (`/direitos-autorais#confirmar=...`) |
| `confirmCopyrightClaim(token)` | número do pedido e prazo; nulo se o link venceu ou já foi usado |
| `copyrightClaims(status, first, after)`, `waitingClaimCount` | `copyright.manage`; sem `status`, o que espera uma decisão |
| `decideCopyrightClaim(id, takeDown, answer)` | tira do ar (as moedas usadas voltam) ou recusa, e responde por e-mail |
| `settleCopyrightClaim(id, bringBack, answer)` | põe de volta como estava, ou mantém fora do ar depois de uma contestação |
| `resendClaimAnswer(id)` | quando `answeredAt` ficou vazio |
| `takedowns(workId)` / `contestTakedown(id, text)` | quem publica (`works.manage` ou `chapters.manage`), sem os dados de quem pediu |

### Leitura offline

Só para assinantes, em obras que não a proíbem. O navegador guarda as páginas por 30 dias;
a API decide quem pode baixar e, quando há internet, o que pode continuar guardado.

| Operação | Observação |
|----------|------------|
| `canDownload(workId)` | se quem pergunta pode baixar capítulos da obra |
| `GET /downloads/{capítulo}/{página}` | a imagem, com o token no cabeçalho `Authorization`; cada página confere a assinatura. Até 5000 por hora por conta |
| `checkDownloads(chapterIds)` | até 500: fim da assinatura e quais capítulos podem ficar; o leitor apaga os outros |
| `downloadsAllowed(workId)` / `setDownloadsAllowed(workId, allowed)` | `works.manage`, com auditoria |

### Meus dados

| Operação | Observação |
|----------|------------|
| `myData` | cópia de tudo o que há sobre a pessoa, sem segredos nem dados de outras; 10 por hora |
| `deleteAccount(password)` | apaga a conta na hora. Pedidos ficam sem a pessoa; comentários perdem o texto. Quem tem `admin.access` precisa sair do cargo antes |

### Progresso e sincronização

```graphql
mutation($i: ReadingProgressInput!) {
  updateReadingProgress(input: $i) {
    applied
    progress { pageNumber completed version chapter { id } }
  }
}
# $i = { chapterId, pageNumber, completed, clientUpdatedAt: "2026-12-21T10:00:00Z", deviceId: "web-abc" }
```

- **Conflitos:** vence a atualização com o `clientUpdatedAt` mais recente (o horário em
  que a posição mudou no dispositivo). Uma atualização mais antiga (por exemplo, de um
  dispositivo que estava offline) é ignorada e retorna `applied: false` com o estado atual
  do servidor, que o cliente deve adotar. Horários mais de 5 min no futuro são limitados.
- **Idempotência:** reenviar a mesma atualização não altera nada (`applied: false`,
  mesma `version`), então o cliente pode repetir com segurança após falhas de rede.
- **Concorrência:** a linha é bloqueada na transação e o `upsert` só sobrescreve dados
  mais antigos, mesmo em primeiras gravações simultâneas.
- O histórico registra toda leitura; `completed` é permanente por capítulo. Atualizações
  antigas não movem a página do histórico. A primeira leitura de um capítulo por usuário
  incrementa a popularidade da obra.
- `pageNumber` precisa estar entre 1 e `pageCount` do capítulo.

### Google e links compartilhados

Para o servidor do leitor, sem conta e sem dados de quem visita:

| Endereço | O que devolve |
|---|---|
| `GET /share/head?path=/obras/…` | as tags da página: título, descrição, capa, endereço canônico, `noindex` e dados estruturados. Uma página que não existe ou não é pública recebe as gerais |
| `GET /share/covers/{id}` | a capa (640 px) de uma obra pública que não seja adulta, num endereço que não expira |
| `GET /share/sitemap.xml`, `GET /share/robots.txt` | o mapa do site e as regras para buscadores |

`Work.shareTitle` e `Work.shareDescription` (até 100 e 200 caracteres) são o texto próprio do
link; vazios, valem o título e a sinopse.

### Anúncios

Anúncios próprios do site e, se ligada, uma rede (Google ou A-ADS). `adPlace(app: true)` é a consulta do aplicativo. Menos `adPlace` e `countAd`, tudo exige `ads.manage`, e as mudanças vão para a auditoria.

| Operação | O que faz |
|---|---|
| `adPlace(position, workSlug)` | pública: o que vai no lugar. `ad` é um anúncio próprio e `network`, um bloco da rede; os dois são `null` se não há, se estão desligados ou se a pessoa é assinante, também de cortesia. A escolha usa só o lugar, o gênero e a classificação da obra e o peso. Com os dois, a rede vem antes, só para quem aceitou |
| `countAd(id, position, event)` | pública: soma uma exibição (`VIEW`) ou um clique (`CLICK`). Acima de 600 exibições ou 30 cliques por hora, o mesmo IP deixa de contar |
| `adDays(id, days)` | somas por dia de Brasília e por lugar |
| `ads` | todos os anúncios, dos mais novos aos mais antigos |
| `saveAd(id, input)` | cria ou muda um anúncio; com imagens, vai em multipart (`input.image`, `input.mobileImage`). `confirmsAllowed` precisa ser `true`: quem salva declara que não é de apostas, bebidas, cigarro ou conteúdo adulto |
| `setAdPaused(id, paused)` / `deleteAd(id)` | pausar guarda o cadastro; excluir leva as imagens junto |
| `adsEnabled` / `setAdsEnabled(enabled)` | liga ou desliga todos de uma vez; começam desligados |
| `adNetwork` / `saveAdNetwork(input)` | conta do AdSense e, por lugar, `OWN`, `NETWORK` ou `OWN_FIRST` (a rede quando não há próprio). `CHAPTER_END` só aceita `OWN`; na obra, a rede só vai nas de classificação `SAFE` |
| `aads` / `saveAads(input)` | banners da A-ADS: `site`, `app`, `unit` (o número do bloco, um para tudo) e, por lugar, o que aparece e o tamanho no celular (320x50, ou 300x250 com `phoneTall`); telas largas recebem 728x90. No site, não funciona junto com o Google (`CONFLICT`) |

- Posições: `HOME`, `CATALOG`, `WORK` e `CHAPTER_END`. Não existe posição entre as páginas.
- Imagens: JPEG, PNG ou WebP sem animação, até 500 KB. Computador: 600 px de largura ou
  mais, de 2 a 10 vezes mais larga que alta. Celular: 300 px ou mais, de quadrada a 10 vezes.
- `genreIds` só vale nas páginas de uma obra; vazio, qualquer obra.

### Dados de fontes públicas

Preenchem uma obra nova a partir do AniList ou do MangaUpdates. Exigem `works.manage`; ligar
e desligar, `sources.manage`. Consultar não salva nada: quem cria a obra é `createWork`.

| Operação | O que faz |
|---|---|
| `workSources` / `setWorkSource(source, enabled)` | fontes e quais estão ligadas (todas começam desligadas) |
| `searchWorkSource(source, text)` | até 10 obras por nome; um link de qualquer fonte ligada decide a fonte. `hits.thumbnail` traz a capa pequena em base64; peça em uma segunda busca igual, porque demora mais |
| `sourceWork(source, externalId)` | os dados já nas palavras daqui: cada nome vem com `id` quando existe no catálogo; `lookalikes` são as obras que podem ser a mesma |
| `sourceCover(source, externalId)` | a capa em base64, para conferir e enviar com `setWorkCover`; exige também `media.upload` |
| `createWork(input: { source, synopsisUntranslated, … })` | guarda de onde veio e se falta traduzir a sinopse; escrever outra sinopse limpa a marca |
| `linkWorkSource(workId, link)` / `unlinkWorkSource(workId, source)` | liga uma obra existente a uma página da fonte, uma por fonte, sem mudar os dados; auditado |
| `Work.sources` | fontes a creditar, com o link; pública, e continua mesmo com a fonte desligada |

Quando a fonte não responde, limita ou recusa, a resposta traz `problem` em vez de um erro. As
respostas ficam guardadas por até 1 hora, e o total de perguntas por minuto é limitado para todos.

## Estatísticas de leitura

`siteStats(days: Int = 30, workId: ID)` (permissão `stats.view`, `days` entre 1 e 366): leituras por dia de Brasília, as 100 obras e os 100 capítulos mais lidos. Com `workId`, todos os capítulos publicados da obra, em ordem, e quantos pararam em cada um.

- **Leitura:** uma pessoa conta uma vez por dia em cada capítulo. **Terminada:** na primeira vez que chega à última página.
- Quem tem conta é contado por `updateReadingProgress`. Visitantes, por `countReading(chapterId, finished)`, pública: conta só capítulo aberto a todos, não faz nada com sessão iniciada e, depois de 300 por hora do mesmo IP, para de contar sem dar erro. Quem garante "uma vez por dia" para visitantes é o navegador, então esse número é aproximado.
- `subscriptions` (pagas, encerradas sem continuação e devolvidas) só vem para quem também tem `billing.manage`.
- Obras na lixeira saem das listas, mas continuam no total por dia.

## Painel (dashboard)

`adminDashboard(days: Int = 14)` (permissão `dashboard.read`, `days` entre 1 e 180; `topWorks` traz `cover`)
retorna:

- `totals`: obras por estado de publicação e na lixeira, capítulos publicados,
  rascunhos e excluídos, páginas, bytes de mídia, mídias aguardando limpeza
  (`media-gc`), usuários (total, ativos, suspensos/banidos, novos em 7 dias), leitores
  ativos em 7 dias e sessões ativas;
- `activity`: uma linha por dia (`day`, `newUsers`, `chaptersPublished`,
  `activeReaders`), incluindo dias sem atividade;
- `topWorks`: obras mais lidas (`viewCount`, `favorites`, `lastChapterAt`);
- `upcomingChapters`: as 10 próximas publicações agendadas (`scheduledAt`).

## Obras adultas

`siteSettings` e `setAdultWorks(enabled, takesResponsibility)` (permissão `security.manage`).
Começa **desligado**: obras `MATURE` podem ser cadastradas, mas `publishWork` responde
`CONFLICT`, e as já publicadas somem para todos (`Work.offAir: true`, visível no painel) sem
mudar de situação. Ligar exige `takesResponsibility: true` e fica na auditoria. A coluna
`works.off_air` é calculada por um gatilho do banco; toda consulta pública a respeita.

## Versão mínima do aplicativo

`setAppMinVersion(version)` (permissão `security.manage`) escolhe o aplicativo Android mais antigo que ainda
funciona, no máximo a versão da própria API; vazio, todos. `appMinVersion` é pública: o
aplicativo a consulta antes do login.

## Grupos de tradução

Quem traduz os capítulos. As pessoas do grupo não recebem permissões do site: a cada pedido, a API
carrega os grupos ativos em que a pessoa trabalha (`Actor.groups`), e cada alteração confere, com o
capítulo travado, se ele é creditado ao grupo, se a obra está liberada e se é um rascunho. O crédito
sozinho não dá acesso. O líder só trabalha com a verificação em duas etapas ligada.

| Operação | Regra |
| --- | --- |
| `groups(search, status, first, after)` | por nome; sem `status`, os ativos e os encerrados. Com `status`, `groups.manage` |
| `group(id \| slug)`, `Chapter.groups`, `Work.groups` | públicos; um grupo suspenso só aparece para `groups.manage` |
| `works(filter: { groupId })` | obras com capítulo publicado do grupo |
| `saveGroup(id, input)` | `groups.manage`; o que não for enviado fica vazio. Links só com `https` |
| `setGroupLogo(id, file)`, `setGroupStatus(id, status, note)` | `groups.manage`; suspender exige um motivo |
| `creditChapters(chapterIds, groupIds)` | `groups.manage`; troca os créditos de até 500 capítulos por até 5 grupos |
| `inviteToGroup(id, username, role)` | líder (só membros) ou `groups.manage`; a pessoa responde com `answerGroupInvite(id, accept)` |
| `removeFromGroup(id, userId)` | sem `userId`, a própria pessoa sai; o líder remove membros, e `groups.manage`, qualquer um |
| `setGroupRole(id, userId, role)`, `assignGroupWorks(id, workIds, assigned)` | `groups.manage` |
| `showInGroup(id, shown)` | cada pessoa decide se aparece na página do grupo; começa desligado |
| `ScanGroup.team`, `ScanGroup.assignedWorks` | pessoas do grupo e `groups.manage`; para os outros, `null` |
| `createChapter(workId, groupId, input)` | com `groupId`, para pessoas do grupo numa obra liberada; entra na ordem pelo número |
| `submitChapter(id, authorized, at)` | pessoa do grupo; exige a declaração (`groupDeclaration`), guardada com quem e quando. Espera revisão ou, em grupo de confiança, publica na hora ou agenda em `at` |
| `withdrawChapter(id)` | pessoa do grupo; tira da revisão para mudar |
| `chaptersToReview`, `reviewChapter(id, approve, note)` | `groups.manage`; aprovar publica (ou agenda na data pedida), devolver exige `note` |
| `setGroupLimits(id, trusted, maxMegabytes, maxChaptersDay)`, `ScanGroup.limits` | `groups.manage` muda; as pessoas do grupo veem |
| `suggestWork(id, title, link, note)`, `ScanGroup.suggestions` | pessoas do grupo; até 10 esperando resposta |
| `workSuggestions`, `answerWorkSuggestion(id, workId, answer)` | `groups.manage`; com `workId`, aceita e libera a obra |
| `waitingFromGroups` | `groups.manage`; quantos capítulos, sugestões, pedidos e grupos denunciados esperam |
| `groups(followed)`, `followGroup(id, follow)`, `ScanGroup.following`, `followerCount` | seguir avisa de cada capítulo novo do grupo; um aviso só para quem também acompanha a obra, e obras silenciadas continuam em silêncio |
| `ScanGroup.people` | quem escolheu aparecer na página; público |
| `ScanGroup.stats(days)` | somas das leituras dos capítulos do grupo; pessoas do grupo e `groups.manage` |
| `requestGroup(name, link, note)`, `myGroupRequest` | leitor; só com `siteParts.groupRequests` ligado (`openGroupRequests`, `groups.manage`) |
| `groupRequests`, `answerGroupRequest(id, accept, answer)` | `groups.manage`; aceitar cria o grupo e torna a pessoa líder |
| `reportGroup(id, reason, details)`, `groupReports`, `closeGroupReports(id)` | leitor denuncia; `groups.manage` vê (sem saber quem) e encerra |
| `ScanGroup.takedowns`, `groupsTakenDownAgain` | retiradas por direitos autorais em um ano; a lista traz os grupos ativos com duas ou mais, até `closeGroupReports` |
