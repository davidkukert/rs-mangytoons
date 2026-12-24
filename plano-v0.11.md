# Plano da v0.11: scanlators

**Objetivo:** cada grupo tem página própria, equipe e acesso para enviar os seus capítulos, e o leitor vê e segue quem traduziu.

> **Situação:** aprovado em 2026-12-24, concluído em 2026-12-24: site e aplicativo 0.11.0 no ar, testado no celular.

## Como é hoje
- Os capítulos não guardam o grupo, e as permissões valem para o site inteiro: quem pode mexer em capítulos mexe em todos.
- Só existe um capítulo por obra, número e idioma.

## Como vai funcionar
- **Leitor:** o nome do grupo aparece no capítulo, na obra e nos lançamentos. A página do grupo mostra logo, descrição, links, membros que aceitaram aparecer, obras e capítulos. Dá para seguir e receber avisos.
- **Grupo:** o líder convida membros. A equipe usa o painel atual, mas só vê o que é dela.
- **Você:** aprova grupos, define em quais obras cada um trabalha, revisa capítulos e suspende grupos.

## Fase 1: Grupos e créditos
- Cadastro de grupos no painel, com logo, descrição, links e situação (ativo, suspenso ou encerrado).
- Um ou mais grupos por capítulo, para trabalhos em conjunto. Capítulos atuais ficam sem grupo, e você pode atribuir vários de uma vez.

## Fase 2: Equipe e permissões
- Papéis no grupo: **líder** (membros, página e capítulos) e **membro** (capítulos). O convite é aceito com a conta do site.
- Toda ação confere na API se o capítulo é do grupo, incluindo páginas, imagens, agendamento e exclusão. Testes tentam mexer no que é de outro grupo.
- Grupos não acessam usuários, vendas, doações, textos do site nem capítulos pagos.
- Verificação em duas etapas obrigatória para líderes. As ações entram na auditoria.

## Fase 3: Envio e revisão
- O grupo envia um capítulo ou um ZIP, organiza as páginas e manda para revisão. Você aprova ou devolve com um motivo, e o grupo é avisado.
- Grupos de confiança podem publicar sem revisão; você liga isso em cada grupo.
- Limite de espaço e de envios por dia em cada grupo, porque a VPS tem cerca de 28 GB livres.

## Fase 4: Leitor e aplicativo
- Página do grupo, lista de grupos, filtro no catálogo, seguir e avisos, sem repetir o aviso para quem já acompanha a obra.
- Pedido para cadastrar um grupo, com fila no painel.
- Estatísticas de leitura para o grupo, só das obras dele e sem mostrar quem leu.

## Fase 5: Direitos autorais e termos
- Em cada envio, o grupo declara que tem autorização. O registro guarda quem declarou e quando.
- Uma retirada aceita avisa o grupo e bloqueia o reenvio. Retiradas repetidas alertam você para suspender o grupo.
- **Termos:** avisar que a doação a um grupo é feita fora do site, direto para ele, e que não nos responsabilizamos por sites e links externos. O mesmo aviso aparece junto do link, e links denunciados podem ser removidos.
- **Risco:** tradução sem autorização pode gerar retirada e processo, e a declaração do grupo não elimina a sua responsabilidade. Também pode encerrar a conta do LivePix. Recomendo um advogado antes de abrir a grupos de fora.

## Fase 6: Release v0.11.0
- Migrações que permitem voltar à 0.10. Teste com um grupo de confiança antes de abrir os pedidos.
- Peço sua confirmação antes de mexer na VPS e antes da tag. O aplicativo precisa de nova assinatura sua.

## Decisões para você (sigo a recomendação se não comentar)
- **Quem cria grupos (decidido):** só você no início. O formulário de pedidos vem desligado, com um botão no painel.
- **Dois grupos no mesmo capítulo (decidido):** uma versão só por capítulo na v0.11. Permitir várias muda leitura, progresso, comentários e downloads.
- **Obras novas (decidido):** o grupo sugere pelo painel e você cria, para evitar obras repetidas.
- **Doação para o grupo (decidido):** só um link do próprio grupo na página dele, sem o dinheiro passar pelo site.

## Como será feito
- Commits direto na `main`, só avançando com o CI verde. Em cada fase: testes da API, E2E, acessibilidade, 320 px e os três temas.

**Fora desta versão:** várias versões do mesmo capítulo, divisão de receita, chat interno, controle de etapas da tradução e importação automática de outros sites.
