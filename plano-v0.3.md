# Plano da v0.3 --- publicação e notificações

> **Situação:** aprovado em 2026-12-21, com as propostas da seção 6. As
> alternativas ficam registradas lá. Fases 0 a 3 concluídas em 2026-12-22;
> versão 0.3.0 preparada na Fase 4.

## 1. Objetivo

Dar ao leitor um motivo para voltar (saber que saiu capítulo novo) e reduzir
o trabalho de quem publica (agendar e enviar vários capítulos de uma vez).

## 2. Situação atual

-   Um capítulo é `draft` ou `published`. Publicar é sempre manual e
    imediato (`App::set_chapter_status`), e exige ao menos uma página.
-   `published_at` guarda a **primeira** publicação: despublicar e publicar
    de novo não muda a data.
-   O leitor só descobre capítulos novos abrindo o site ("Novos capítulos",
    selo "Novo").
-   A API não tem nenhuma tarefa em segundo plano.
-   Páginas são enviadas para um capítulo já criado, até 200 por envio e
    1000 por capítulo. A requisição multipart fica inteira na memória
    (limite padrão de 256 MiB).
-   A API só encerra de forma limpa com Ctrl+C (`SIGINT`); o `SIGTERM`, que
    o Docker envia por padrão, não é tratado.

## 3. Fases

Um commit por fase, como em [`docs/conventions.md`](docs/conventions.md).

### Fase 1 --- Publicação agendada

**Dados:** coluna `chapters.scheduled_at TIMESTAMPTZ NULL`, com índice parcial
sobre os agendados. O capítulo continua `draft` até a hora, então nenhuma
consulta pública muda e não há risco de vazar conteúdo antes do tempo.

**API**

-   `scheduleChapter(id, at)` e `unscheduleChapter(id)`, com a permissão
    `works.publish`, as mesmas validações da publicação e data no futuro.
-   Publicar manualmente ou mandar para a lixeira cancela o agendamento.
    A última página de um capítulo agendado não pode ser removida.
-   Tarefa periódica no processo da API (a cada 30 s): busca os vencidos com
    `FOR UPDATE SKIP LOCKED`, o que a torna segura com várias réplicas, e
    publica cada um na própria transação. Se a API ficou fora do ar, publica
    os atrasados ao voltar.
-   A publicação manual e a agendada passam pela **mesma função**. É nela que
    a Fase 3 cria as notificações.
-   Auditoria: `chapter.scheduled`, `chapter.unscheduled` e
    `chapter.published`, este com a indicação de que foi agendado.
-   Encerramento limpo com `SIGTERM`, para não cortar a tarefa num deploy.
-   Métrica de falhas da tarefa, com alerta no Prometheus.

**Painel:** "Publicar agora" ou "Agendar" no editor do capítulo, selo
"Agendado para…" nas listas e bloco "Próximas publicações" no início. A data é
digitada no fuso do navegador, mostrado ao lado do campo, e gravada em UTC.

**Aceite**

-   Um capítulo agendado não aparece para leitores antes da hora em nenhuma
    consulta, e aparece em até 1 min depois dela.
-   Duas instâncias da tarefa ao mesmo tempo publicam uma única vez.
-   Um capítulo que não pode ser publicado não impede os outros.

**Commit:** `feat: schedule chapter publication`

### Fase 2 --- Importação em lote

**Abordagem:** o ZIP ou CBZ é aberto **no navegador** do operador, e as
páginas seguem pelo `uploadPages` que já existe. Assim o servidor não precisa
lidar com arquivos compactados maliciosos (*zip bombs*, caminhos forjados), o
limite por requisição não muda e cada imagem continua validada pela API.

**Painel:** tela "Importar capítulos" na obra.

1.  Soltar um ou mais arquivos. Um CBZ é um capítulo; num ZIP, cada pasta com
    imagens é um capítulo.
2.  Conferir uma tabela editável com número (deduzido do nome, por exemplo
    `Cap. 012.5`), título, volume, quantidade de páginas e avisos: número
    repetido, já existente ou não reconhecido, e arquivo ignorado.
3.  Importar, com progresso por capítulo. Uma falha não derruba os demais, e
    "Tentar novamente" continua de onde parou, sem duplicar páginas.
4.  Os capítulos entram como rascunho. No fim, é possível publicar os
    selecionados ou agendá-los com intervalo (por exemplo, um por semana).

As páginas são ordenadas pela ordem natural do nome (`2.jpg` antes de
`10.jpg`). Arquivos de sistema (`__MACOSX`, `Thumbs.db`) são ignorados.

**Limites:** lotes por quantidade e tamanho, abaixo do limite da API, e
extração de um capítulo por vez, para não esgotar a memória do navegador.
CBR/RAR e PDF ficam de fora.

**Aceite**

-   Importar 10 capítulos com 200 páginas no total, com uma queda de rede no
    meio, termina sem página duplicada, faltando ou fora de ordem.
-   Sem mudança na CSP de produção.

**Commit:** `feat(admin): import chapters from zip and cbz files`

### Fase 3 --- Notificações de novos capítulos

**Quem recebe:** quem tem a obra na biblioteca como "Lendo" ou nos favoritos,
exceto se silenciou a obra. "Pausada", "Abandonada" e "Concluída" não geram
aviso, a menos que a obra também seja favorita.

**Dados**

-   `notifications`: usuário, obra, capítulo, criação e leitura, com
    unicidade por usuário e capítulo.
-   `notification_mutes`: usuário e obra.

**Regras**

-   Criadas na mesma transação da publicação, com um único
    `INSERT ... SELECT`. Só a **primeira** publicação de um capítulo avisa;
    corrigir e republicar, não.
-   Se a obra ainda não é pública, não há aviso.
-   Vários capítulos da mesma obra aparecem agrupados ("3 capítulos novos").
-   Capítulos despublicados ou excluídos somem da lista e da contagem.
-   Ler o capítulo marca o aviso como lido. Avisos com mais de 90 dias são
    apagados pela tarefa periódica.

**API:** `myNotifications`, `unreadNotificationCount`,
`markNotificationsRead`, `markAllNotificationsRead` e `setWorkMuted`. Cada
usuário só alcança os próprios avisos.

**Leitor:** sino com contagem no cabeçalho (também no celular), painel com os
recentes, página `/notificacoes` e botão de silenciar na página da obra. A
contagem é atualizada ao abrir, ao voltar para a aba e a cada 2 min com a aba
visível. WebSocket não se justifica para esse volume.

**Aceite**

-   Publicar, agendado ou não, gera exatamente um aviso por seguidor.
-   Publicar um capítulo de uma obra com 10 mil seguidores leva menos de 2 s.
-   Sino, painel e página sem violações no axe e utilizáveis por teclado.

**Commit:** `feat: notify readers about new chapters`

### Fase 4 --- Release v0.3.0

CHANGELOG, documentação da API e de operação, referências visuais,
[checklist de release](docs/operations/release-checklist.md), tag e imagens.

**Commit:** `chore: release v0.3.0`

## 4. Ordem

O agendamento vem primeiro porque cria a tarefa periódica e a função única de
publicação de que as notificações dependem. A importação usa o agendamento no
último passo e é independente das notificações: as fases 2 e 3 podem trocar de
ordem.

## 5. Validação por fase

-   `scripts/check.sh`, E2E e axe verdes.
-   Testes de integração no PostgreSQL para as regras de cada fase, incluindo
    permissões e concorrência.
-   Migrações apenas aditivas, com `down`, compatíveis com a v0.2.0 para
    permitir rollback.

## 6. Decisões tomadas

| Decisão | Proposta | Alternativa |
|---|---|---|
| Quem é avisado | "Lendo" e favoritos | Só quem ativar "Seguir" em cada obra |
| Obras em "Quero ler" | Não avisa | Avisa também |
| Onde abrir o ZIP | No navegador | No servidor: permite arquivos maiores e envio por API, mas exige proteção contra *zip bombs* e fila de processamento |

## 7. Fora de escopo

-   Avisos por e-mail e push: dependem de consentimento, descadastro e fila de
    envio. Ficam para depois de medir o uso dos avisos no site.
-   SSR e SEO, leitura offline, comentários e avaliações.
-   Importação automática de fontes externas.
