# Modelo de dados

Migrações em `migrations/` (SQLx, reversíveis). Aplicar: `scripts/dev-api.sh migrate`;
reverter tudo (somente fora de produção): `cargo run -p api -- migrate-down 0`.

## Convenções

- IDs `UUID` (v7 gerados pela aplicação; `gen_random_uuid()` como padrão no banco).
- Datas `TIMESTAMPTZ` em UTC: `created_at`, `updated_at`, `deleted_at` (exclusão lógica).
- Campos de auditoria `created_by` / `updated_by` nas entidades editoriais.
- Enums como `TEXT` + `CHECK` (fácil de evoluir; espelhados em `crates/domain`).
- Unicidade de slugs/números via índices únicos **parciais** (`WHERE deleted_at IS NULL`).

## Entidades

| Grupo | Tabelas | Observações |
|-------|---------|-------------|
| Identidade | `users`, `roles`, `permissions`, `role_permissions`, `user_roles` | E-mail/username únicos (case-insensitive). Cargos de sistema: `admin`, `editor`, `moderator`, `reader`. |
| Sessões | `sessions`, `session_refresh_history`, `password_reset_tokens` | Somente hashes SHA-256 de tokens. O histórico guarda tokens já trocados, para perceber um token roubado. |
| Segurança/auditoria | `security_events`, `audit_logs` | Eventos de login/sessão; alterações administrativas com diff antes/depois. |
| Catálogo | `works`, `creators`, `work_creators`, `genres`, `categories`, `tags`, `work_genres`, `work_categories`, `work_tags` | Autor e artista são `creators` com papel (`author`/`artist`) na relação. `works.search_text` + índice trigram para busca. `works.show_schedule` diz se os leitores veem a data dos capítulos agendados; `works.off_air`, calculada por gatilho, tira do ar as adultas enquanto não liberadas. |
| Conteúdo | `volumes`, `chapters`, `pages`, `media` | `chapters.position` define a ordem; `chapters.scheduled_at` marca o rascunho que a API publicará sozinha; `pages.page_number` é único por capítulo (restrição adiável para reordenação). `media` guarda só metadados e a chave do objeto S3; `media.variants` (JSONB) lista as cópias reduzidas; `media.copies_state` diz se as de uma página esperam, foram feitas ou nunca foram. |
| Usuário | `library_entries`, `favorites`, `reading_progress`, `reading_history` | Progresso por (usuário, obra) com `client_updated_at` para resolver conflitos. Histórico por (usuário, capítulo). |
| Avaliações | `ratings` | Uma nota (1 a 10) por (usuário, obra). Um gatilho mantém `works.rating_count` e `rating_sum`; `rating_rank` (coluna gerada) ordena "Mais bem avaliadas": 0 com menos de 5 notas, depois a média puxada para 7 como se houvesse mais 10 notas. |
| Vitrine | `featured_works`, `collections`, `collection_works`, `announcements` | Destaques, coleções ordenadas e avisos do início. Alterações passam por uma trava única (`pg_advisory_xact_lock`), para posições e limites valerem com várias pessoas editando. Coleções e avisos são apagados de vez: a auditoria guarda o conteúdo, e as obras não são afetadas |
| Listas dos leitores | `reading_lists`, `reading_list_works`, `list_reports`, `list_likes`, `user_notices` | Até 50 por conta e 200 obras cada; privadas até a pessoa publicar. Com palavra proibida, só aparecem quando `approved_version = version`. `user_notices` guarda os avisos que não são de capítulo. As mudanças de uma lista esperam umas pelas outras (`FOR UPDATE`) |
| Comentários | `comments`, `comment_reports`, `banned_words`, `comment_suspensions`, `comment_settings` | Um nível de resposta (`parent_id`). `queued_at` é a fila de moderação, `hidden_at` é reversível e `deleted_at` apaga o texto (a linha fica para segurar as respostas). `version` cresce a cada edição. `works.comments_enabled` desliga em uma obra |
| Relatos | `reports` | Problema em um capítulo, com página opcional e estado `open`, `resolved` ou `rejected`. Um índice único parcial impede repetir o mesmo relato enquanto está aberto. O relato resolvido é o próprio aviso do leitor (`notice_read_at`), por 90 dias |
| Listas em grupo | `list_members`, `list_invites` | Um convite por lista, só com o hash. Toda edição trava a linha da lista, então edições ao mesmo tempo não se perdem. `comments` pertence a um capítulo ou a uma lista (`comments_place`) |
| Perfis e pessoas | `profiles`, `profile_reports`, `follows`, `user_blocks` | Id próprio, para não expor a conta. A moderação usa as mesmas colunas das listas. Seguir e bloquear entre duas pessoas esperam uma pela outra (trava por par). `reading_lists.announced_at` garante um só aviso por lista |
| Anúncios | `ads`, `ad_settings`, `ad_places`, `ad_days` | Anúncios próprios, a chave que liga todos e a da rede (começam desligadas) e o que vai em cada lugar. `ad_days` só tem somas por dia e lugar, sem quem viu. `genre_ids` não é chave estrangeira: um gênero apagado não pode virar um anúncio para todas as obras |
| Estatísticas | `reading_days` | Só somas por capítulo e dia de Brasília: leituras e terminadas, com e sem conta. Nada diz quem leu, então limpar o histórico ou excluir a conta não muda os números. A migração começa a tabela com a primeira leitura de cada pessoa em cada capítulo, tirada do histórico |
| Fontes de dados | `work_source_settings`, `work_sources` | Quais fontes estão ligadas e de onde vieram os dados de cada obra. `works.synopsis_untranslated`: a sinopse importada ainda não foi reescrita |
| Assinaturas | `billing_settings`, `plans`, `orders`, `access_periods`, `renewals`, `early_access` | Um pedido guarda nome, dias e preço do momento da compra, e sobrevive à conta (`user_id` nulo). O acesso é a soma dos períodos, comprados ou de cortesia. `chapters.free_at`: até lá, só assinantes recebem as páginas |
| Envios | `push_subscriptions`, `email_settings`, `deliveries` | Um navegador por sessão; some com ela. O resumo só vai para `confirmed_email` enquanto for igual ao da conta. `deliveries` é a fila de push (um aviso) e e-mail (um intervalo), lida com `SKIP LOCKED`. Aviso com `in_bell` falso só existe para push ou e-mail |
| Notificações | `notifications`, `notification_mutes`, `notification_preferences` | Um aviso por (usuário, capítulo), criado na transação que publica o capítulo pela primeira vez; apagado após 90 dias por uma tarefa da API. Silenciamento por (usuário, obra). Respostas a comentários são `user_notices` com `comment_id` e somem se a resposta sair de vista. `notification_preferences` guarda só o que difere do padrão (sino ligado). |

## Estratégia de exclusão lógica

| Entidade | Exclusão | Restauração | Física |
|----------|----------|-------------|--------|
| Obras, criadores, gêneros, categorias, tags, volumes, capítulos | `deleted_at = now()` | `deleted_at = NULL` (falha com conflito se o slug/número já foi reutilizado) | apenas com `content.purge` |
| Mídia | `deleted_at` + remoção da página | — | limpeza de objetos órfãos (rotina futura) |
| Usuários | status `suspended`/`banned`; `deleted_at` reservado para anonimização | alteração de status | — |
| Dados do leitor (biblioteca, favoritos, progresso) | remoção física (dados do próprio usuário) | — | — |

## Seed de desenvolvimento

`scripts/dev-api.sh seed` aplica migrações e insere dados **fictícios** e idempotentes
(gêneros, categorias, tags, criadores, 5 obras — uma em rascunho — e capítulos).
Não há credenciais no seed SQL.
