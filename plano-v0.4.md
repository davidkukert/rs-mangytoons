# Plano da v0.4: participação dos leitores e curadoria

**Objetivo:** dar voz a quem lê e dar ao painel controle sobre a vitrine e o retorno dos leitores. Cada fase entrega algo no leitor **e** no painel.

> **Situação:** aprovado em 2026-12-22. Fases 1 a 4 concluídas em 2026-12-22. Fase 5: versão 0.4.0 preparada, falta a tag.

## Fase 1: Avaliações e desempenho das obras
- **Leitor:** nota de 1 a 10 na página da obra (uma por conta, pode mudar ou remover), média nos cartões e ordenação "Mais bem avaliadas". Só avalia quem já leu um capítulo.
- **Painel:** aba "Desempenho" na obra, com leitores por capítulo, onde as pessoas param de ler, favoritos e distribuição das notas.
- A média só aparece a partir de 5 notas; a ordenação compensa obras com poucas notas.

## Fase 2: Vitrine, coleções e avisos
- **Painel:** escolher e ordenar os destaques do início; criar coleções ("Para começar", "Terror curto"); publicar avisos com início e fim.
- **Leitor:** destaques escolhidos, coleções no início com página própria e faixa de aviso que pode ser fechada.
- Sem nada configurado, o início continua automático, como hoje. Nova permissão `showcase.manage`.

## Fase 3: Relatar problemas
- **Leitor:** botão "Relatar problema" no capítulo (página faltando, fora de ordem, ilegível, outro), já com a página atual, e aviso no sino quando for resolvido.
- **Painel:** fila "Relatos" agrupada por capítulo, com link para o editor, estados aberto, resolvido e recusado, e contagem no menu. Nova permissão `reports.manage`.

## Fase 4: Comentários com moderação
- **Leitor:** comentários por capítulo, com um nível de resposta, marca de spoiler, edição e exclusão do próprio texto e denúncia. Só texto, sem links clicáveis nem imagens.
- **Painel:** denúncias na fila da Fase 3; ocultar, restaurar e suspender a pessoa de comentar, tudo na auditoria; desligar comentários por obra ou no site todo. Nova permissão `comments.moderate`.
- **Palavras proibidas:** lista editável no painel. O comentário é publicado na hora, mas, se contiver uma delas (ignorando maiúsculas e acentos, também ao editar), entra na fila com a palavra destacada e aparece na contagem do menu de quem tem `comments.moderate`, que pode manter ou excluir.
- Limite de envio por conta, e os termos de uso ganham regras de convivência.

## Fase 5: Release v0.4.0
- Changelog, documentação, checklist, tag e imagens (peço sua confirmação antes da tag).

## Como será feito
- Um ou mais commits por fase, direto na `main`, só avançando com a CI verde. Migrações apenas aditivas, compatíveis com a 0.3.1.
- Em cada fase: testes de permissão e concorrência no PostgreSQL, E2E, acessibilidade, telas de 320 px e os três temas.
- As fases 1, 2 e 3 são independentes e podem trocar de ordem; a 4 depende da fila da 3.

## Decisões tomadas
- **Comentários (decidido):** entram na v0.4, na Fase 4. É a maior fase e exige alguém moderando no dia a dia.
- **Publicação do comentário (decidido):** na hora; palavras proibidas geram um alerta no painel para revisão.
- **Nota (decidido):** de 1 a 10.

**Fora desta versão:** avisos por e-mail e push, leitura offline, SEO, listas públicas de leitores, pagamentos e aplicativo nativo.
