# Plano da v0.7: ser encontrado, conhecer o público e proteger o painel

> **Situação:** aprovado em 2026-12-23. Fases 1 a 4 concluídas; Fase 5 pronta, falta a tag `v0.7.0`.

**Objetivo:** trazer leitores pelo Google e pelos links compartilhados, mostrar a você o que é lido e proteger as contas que administram o site.

## Fase 1: Aparecer no Google e nos links compartilhados
- **Leitor:** link de obra, capítulo ou lista pública enviado no WhatsApp, Discord ou X mostra capa, título e sinopse. Hoje todas as páginas chegam sem esses dados.
- Mapa do site (`sitemap.xml`), `robots.txt` e dados estruturados de obra. Rascunhos, obras adultas, perfis e páginas de conta ficam fora.
- **Painel:** na obra, prévia de como o link aparece, com título e descrição editáveis.

## Fase 2: Estatísticas de leitura
- **Painel:** nova página "Estatísticas": leituras por dia, obras e capítulos mais lidos, quantos terminam cada capítulo e em qual costumam parar, com CSV. Nova permissão `stats.view`.
- Contas novas, assinaturas e cancelamentos por período. Tudo em somas por dia, sem guardar quem leu o quê além do histórico que já existe.

## Fase 3: Calendário e recomendações
- **Leitor:** calendário da semana com os capítulos já agendados e, na obra, "Próximo capítulo em…". **Painel:** escolher, por obra, se a data aparece.
- **Leitor:** seção "Para você" no início, a partir dos gêneros da biblioteca e do histórico, com o motivo ("Porque você leu…") e opção de desligar no perfil. Nunca é usada em anúncios.

## Fase 4: Segurança das contas
- Verificação em duas etapas por aplicativo autenticador, com códigos de recuperação. Opcional para leitores e, se você ligar, obrigatória para quem acessa o painel.
- Aviso por e-mail quando a conta entra em um aparelho novo.

## Fase 5: Release v0.7.0
- Documentação, changelog, teste de atualização a partir da 0.6.0, tag e imagens. Peço sua confirmação antes da tag.

## Decisões para você (sigo a recomendação se não comentar)
- **Obras adultas (decidido):** o suporte fica pronto, mas **desativado até você liberar** no painel (Fase 4). Enquanto isso, dá para cadastrá-las como rascunho, mas não publicar, e as já publicadas saem do ar sem perder nada. Antes de liberar, a lei brasileira (ECA Digital) exige mais do que a idade declarada: um serviço de verificação de idade e a orientação de um advogado. Esse serviço fica para depois.
- **Google e capítulos (decidido):** o Google indexa as páginas de obras, mas não as imagens dos capítulos.
- **Duas etapas no painel (decidido):** opcional. A chave para torná-la obrigatória vem desligada, e só você decide se um dia a usa.

## Como será feito
- Commits direto na `main`, só avançando com o CI verde. Migrações aditivas, compatíveis com a 0.6.0. Em cada fase: permissões, E2E, acessibilidade, 320 px e os três temas.

**Fora desta versão:** anúncios de rede no aplicativo, site em outros idiomas e verificação de idade por documento.

**Fora do projeto (decidido):** aplicativo para iOS. O aplicativo é só para Android.
