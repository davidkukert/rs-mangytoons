# Changelog

O formato segue [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e o
projeto usa [versionamento semântico](https://semver.org/lang/pt-BR/).

## [Não publicado]

- **Tifaploy:** `api serve --migrate` aplica as migrações antes de abrir, para servidores sem um job separado. O guia
  está em [`docs/operations/tifaploy.md`](docs/operations/tifaploy.md).

## [0.12.3] - 2026-12-28

Páginas prontas mais rápidas e dois consertos visuais. Sem migrações nem configuração obrigatória. O aplicativo
continua na 0.12.0: nada muda para quem o usa.

- **Aviso já fechado:** em aparelho lento, ele ainda aparecia por um instante ao abrir as páginas prontas.
- **Capas mais cedo nas páginas prontas:** a página vai comprimida até o proxy, os estilos não são mais baixados em
  dobro, e as capas não são baixadas de novo na primeira visita.
- **Cor do título em "Entrar":** ficava errada para quem chegava ali a partir de uma página pronta.

## [0.12.2] - 2026-12-28

Páginas prontas sem pulos ao abrir e alertas do servidor no Telegram. Sem migrações nem configuração
obrigatória. O aplicativo continua na 0.12.0: nada muda para quem o usa.

- **As páginas já prontas não pulam mais ao abrir:** o aviso da equipe e o botão "Começar a ler" chegam com a
  página, e a fonte de espera ocupa o mesmo espaço da definitiva.
- **Primeira imagem mais cedo:** os estilos dessas páginas vêm dentro delas, sem esperar por outros arquivos.
- **Alertas do servidor no Telegram:** `deploy/scripts/alerts.sh`, pelo cron, avisa quando o site, um serviço, o
  disco, a memória ou o backup têm problema, e quando voltam ao normal. Sem contêiner novo e sem dados de leitores.
  Só funciona depois de configurado: veja [`docs/operations/deploy.md`](docs/operations/deploy.md).

## [0.12.1] - 2026-12-28

Correções no site e as páginas públicas desenhadas no servidor, que saem desligadas. Sem migrações nem
configuração obrigatória. O aplicativo continua na 0.12.0: nada muda para quem o usa.

- **Início, catálogo e obras abrem mais rápido** para quem não entrou na conta: um serviço novo, `pages`,
  entrega essas páginas já prontas. No teste com 4G lento, a parte principal da tela apareceu em cerca de 1,9 s,
  contra 5 s. Vem desligado: veja [`docs/operations/deploy.md`](docs/operations/deploy.md). Se ele falhar, o site
  funciona como antes.
- **Privacidade:** o texto padrão cita um cookie que diz apenas que o navegador tem uma conta.
- **Link para o aplicativo Android:** quem tocava nele no rodapé lia que o aplicativo ainda não estava disponível, mesmo
  com ele no site. Só recarregando a página aparecia.
- **Visitas da Cloudflare:** com `CLOUDFLARE_SCRIPTS=on`, o navegador volta a enviar a origem que a contagem precisa.

## [0.12.0] - 2026-12-28

Imagens em WebP, backups menores e anúncios da A-ADS, que saem desligados. Uma migração aditiva, sem
configuração obrigatória. **Faça um backup antes de atualizar:** a API passa a apagar imagens de vez.

- **Anúncios da A-ADS** no site e no aplicativo, desligados até alguém ligar em "Anúncios". São só
  banners, num quadro de outro endereço que não alcança a conta de quem lê, no início, no catálogo, na
  página da obra e no fim do capítulo. Aparecem só para quem aceita e diz ter 18 anos ou mais. Antes de
  ligar, siga [`docs/operations/ads.md`](docs/operations/ads.md).
- **Imagens em WebP:** páginas, capas, logos e anúncios enviados são convertidos para WebP, e o arquivo
  original não fica no site. Páginas e capas também podem ser AVIF, TIFF e BMP. As imagens já publicadas não
  mudam. Continuam como vieram as animadas, as altas demais para WebP e as que ficariam mais pesadas.
- **Envio de páginas:** a API não corta mais o envio aos 30 segundos, o que atingia conexões lentas e lotes
  pesados. A conversão para WebP ficou mais rápida (um lote grande caiu de 26 para 16 segundos no teste) e, se ainda
  assim demorar demais, o painel divide o lote sozinho.
- **Aplicativo:** nenhuma janela nem outro aplicativo abre sem um toque.
- **Backups bem menores:** cada backup continua completo, mas as imagens que já estavam no anterior não
  ocupam espaço de novo. 14 backups passam a ocupar mais ou menos uma cópia das imagens. Os antigos
  continuam restaurando.
- **Imagens apagadas saem do servidor sozinhas** 7 dias depois, uma vez por dia. Antes, só rodando
  `media-gc`. Configuração nova e opcional: `MEDIA_GC_DAYS` (`0` desliga). A primeira limpeza acontece
  quando a API sobe.
- `offsite.sh fetch` de um backup que não é o mais novo traz também as imagens apagadas depois dele.

## [0.11.0] - 2026-12-24

Grupos de tradução (scanlators).

- **Painel:** nova seção **Grupos**, com nome, imagem, descrição, links e situação (ativo, suspenso ou
  encerrado). Na obra, dá para creditar muitos capítulos de uma vez, a um ou mais grupos. Permissão
  nova: `groups.manage`, só do administrador.
- **Leitor:** a lista e o fim do capítulo dizem quem traduziu.
- **Equipe do grupo:** líderes e membros são convidados pelo nome de usuário e aceitam no perfil, com a
  conta do site. No painel, em **Meu grupo**, criam capítulos nas obras liberadas para o grupo e só mexem
  nos rascunhos dele. O líder cuida da equipe e da página, e precisa da verificação em duas etapas.
- **Envio e revisão:** o grupo declara que tem autorização e envia um ou vários capítulos. Em
  **Grupos → Revisão**, a equipe do site aprova ou devolve dizendo o que ajustar, e o grupo é avisado.
  Grupos de confiança publicam e agendam sem revisão.
- **Leitor e aplicativo:** lista e página dos grupos, com obras, lançamentos, equipe (só quem escolheu
  aparecer) e links; filtro “Traduzido por” no catálogo; seguir um grupo avisa de cada capítulo novo, uma
  vez só para quem já acompanha a obra; denunciar um grupo.
- **Direitos autorais:** uma retirada avisa os líderes do grupo e impede que ele envie de novo o mesmo
  capítulo. Duas ou mais em um ano aparecem em **Grupos → Revisão** para avaliar a suspensão; uma
  retirada desfeita deixa de contar.
- **Termos, privacidade e direitos autorais** explicam os grupos: a declaração de autorização, a doação
  feita fora do site, direto para o grupo, e que não respondemos por sites e links externos. Quem já
  publicou um texto próprio pelo painel precisa copiar as seções novas.
- **Pedido de cadastro:** formulário para o leitor pedir um grupo, com fila em **Grupos → Revisão**.
  Começa **desligado**; ligue em “Receber pedidos”.
- **Leituras do grupo:** o grupo vê as somas dos capítulos dele, nunca quem leu.
- **Limites por grupo:** espaço (5 GB) e capítulos por dia (20), que podem ser mudados em cada um.
- **Obras sugeridas:** o grupo sugere, a equipe do site aceita ou recusa com um motivo.

## [0.10.1] - 2026-12-24

- **Aplicativo:** as imagens não carregavam na 0.10.0, assinada com o endereço errado. A assinatura agora
  compara os endereços com os do site e para se forem diferentes.

## [0.10.0] - 2026-12-24

Doações sem sair do site, vendas que ligam e desligam no painel e textos das páginas editáveis. Duas
migrações aditivas. Configuração nova e opcional: `DONATIONS`, `LIVEPIX_CLIENT_ID`,
`LIVEPIX_CLIENT_SECRET` e `CLOUDFLARE_SCRIPTS`.

- **Doações:** página **Apoie o Mangytoons**, para doar por Pix com o LivePix sem sair do site ou
  do aplicativo e sem ter conta. Não dá nada em troca, e o site não guarda quem doou nem quanto.
- **Painel:** "Assinaturas" virou **Vendas e doações**, com um botão para cada parte. Com assinaturas
  e moedas desligadas, elas somem do site e todos os capítulos ficam grátis; planos, preços e saldos
  ficam guardados.
- Nos textos das páginas, `{vendas}` ou `{doacoes}` até `{fim}` marcam trechos que só aparecem com
  aquela parte ligada. Os termos originais já usam isso.
- **Painel:** nova seção **Páginas do site**, para editar os textos de Sobre, Termos de uso,
  Privacidade e Direitos autorais, com prévia e volta ao texto original. As versões antigas ficam
  guardadas, e cada compra registra qual versão dos termos foi aceita. Permissão nova:
  `pages.manage`, só do administrador.
- **Privacidade** agora tem página própria. Os links antigos continuam funcionando.
- Os dados de quem vende deixaram de ser obrigatórios. Só o que for preenchido aparece no site.
- **Operação:** o leitor pode ficar atrás do proxy do Cloudflare, com a proteção contra robôs e a
  contagem de visitas dele (`CLOUDFLARE_SCRIPTS=on`). A página de Privacidade explica o uso.
- As imagens só abrem dentro do leitor, do painel e do aplicativo, não pelo link direto nem em outros
  sites (regra no `deploy/Caddyfile`).
- Frase nova no rodapé: "Sua próxima história começa aqui."

## [0.9.0] - 2026-12-24

Moedas para liberar capítulos um a um, e uma página para titulares de direitos autorais pedirem a
retirada de obras. Duas migrações aditivas, sem configuração nova.

### Direitos autorais

- Nova página **Direitos autorais**, no rodapé e em cada obra: o titular pede a retirada sem ter
  conta, para a obra inteira ou só alguns capítulos, e confirma pelo e-mail.
- **Painel:** fila de pedidos com prazo de 5 dias. Um botão tira do ar, a resposta vai por e-mail e
  tudo fica na auditoria. O que saiu não pode ser publicado de novo sem uma nova decisão.
- Quem publicou pode contestar, sem ver os dados de quem pediu. As moedas usadas no que sai do ar
  voltam para os leitores.

### Moedas

- O leitor compra pacotes de moedas com Pix e libera capítulos pagos, um a um, sem assinar. A página
  **Minhas moedas** mostra o saldo, os pacotes, o extrato e as compras. Liberar sempre pede confirmação.
- Assinantes continuam lendo tudo sem gastar moedas. O aplicativo usa o saldo, mas não vende.
- Em cada obra, o capítulo pago pode ficar grátis depois de alguns dias, como antes, ou não ter data.
  Também dá para tornar pagos capítulos já publicados; quem já tinha começado a ler continua lendo.
- **Painel:** aba Moedas em "Assinaturas e moedas", com pacotes, a carteira de cada leitor (dar ou
  retirar moedas, com motivo) e os capítulos mais liberados.
- As moedas voltam sozinhas se um capítulo ainda pago for para a lixeira. Desistir da compra em até
  7 dias devolve tudo, se nenhuma moeda dela tiver sido usada.
- **API:** `earlyAccess` e `setEarlyAccess` viraram `paidChapters` e `setPaidChapters`.

### Operação

- `deploy/scripts/backup.sh` e `restore.sh` voltam a funcionar: o `rclone` recusava duas opções
  juntas, e as imagens não eram copiadas nem restauradas.
- Novo `deploy/scripts/offsite.sh`: mantém uma cópia dos backups fora do servidor, num bucket
  compatível com S3, como o Cloudflare R2.

## [0.8.1] - 2026-12-23

O leitor, o aplicativo e o painel se recuperam sozinhos quando a internet ou o servidor falham.
Sem migrações nem configuração nova.

### Internet ruim

- Nada mais fica carregando sem fim quando a conexão trava: depois de 20 segundos sem resposta,
  o leitor e o painel avisam e oferecem "Tentar novamente". Cada página de um download espera
  até 60 segundos.
- Com o servidor lento, quem já entrou neste aparelho vê a tela em até 4 segundos, em vez de
  esperar a conta carregar.
- **Painel:** o envio de arquivos só é interrompido se parar de avançar por 1 minuto; arquivos
  grandes em conexões lentas continuam até o fim.
- **Aplicativo:** o aviso de versão antiga demais não depende mais da resposta do site.
- O que falhou por falta de conexão carrega de novo sozinho quando a pessoa volta para a tela ou
  a internet retorna. O progresso de leitura e a fila de downloads também são retomados.
- Um capítulo interrompido continua das páginas que já chegaram, em vez de recomeçar do zero. Com
  o servidor fora do ar, ele espera na fila; antes, saía dela depois de três tentativas.
- **Painel:** se o servidor não responder ao abrir, a tela explica que você continua conectado e
  volta para onde você estava. Antes, aparecia a tela de entrar, sem explicação.
- **Painel:** a busca rápida avisa quando falha, em vez de dizer que nada foi encontrado.

### Manutenção

- Dependências atualizadas, sem alertas de segurança pendentes. O único que faltava era de uma
  ferramenta de desenvolvimento, que não vai para o site.

## [0.8.0] - 2026-12-23

Leitura mais leve no celular e o aplicativo pronto para ser oferecido no site. Traz três
migrações aditivas; veja `docs/operations/deploy.md`, inclusive como criar as cópias das páginas
já enviadas.

### Páginas mais leves

- As páginas dos capítulos ganham cópias menores, e o leitor usa a mais leve que ainda fica
  nítida na tela. Com zoom, carrega o original, que continua guardado.
- Novo ajuste "Economizar dados", desligado no início: gastou 41% menos internet nas páginas
  medidas. Vale também para os downloads.
- Para as páginas já enviadas, rode `api media-variants` uma vez (veja `docs/operations/deploy.md`).

### Busca e catálogo

- A busca ignora acentos e pontuação: "ceu" encontra "Céu". Se nada bater, aceita pequenos
  erros de digitação e as palavras em outra ordem. Vale no leitor e, para obras, no painel.
- No catálogo, novos filtros: "Sem estes gêneros" e "Tags".

### Aplicativo Android

- Links do site abrem direto no aplicativo, se ele estiver instalado.
- O aplicativo avisa quando o site oferece uma versão mais nova. No painel, em **Segurança**, dá
  para escolher a versão mínima: as mais antigas param e pedem para atualizar. Só a 0.8.0 e as
  seguintes conhecem esses avisos.
- "Baixar vários", na página da obra, põe um intervalo de capítulos na fila. Ela aparece em
  Downloads, tenta de novo quando a conexão falha e continua ao reabrir o site ou o aplicativo.
- Nova página "Aplicativo", com o arquivo, a versão, o tamanho, o SHA-256 e o passo a passo.
  Só aparece quando o arquivo assinado está no servidor (veja `docs/frontend/android.md`).

### Corrigido

- Tocar num aviso com o aplicativo Android fechado abre a página do aviso. Antes, abria o início.

## [0.7.2] - 2026-12-23

Primeira versão conferida num celular de verdade. Não há migração nem configuração nova desde a
0.7.1. O aplicativo Android precisa ser gerado e instalado de novo para receber os avisos.

### Corrigido

- O aplicativo Android recebe os avisos (push) no celular. Faltava uma permissão, e o aparelho
  descartava as mensagens sem mostrar nada; no sino do aplicativo elas apareciam.
- Os avisos do celular e do navegador somem quando a pessoa os marca como lidos, abre a página
  deles ou sai da conta. Antes, era preciso limpá-los à mão.

## [0.7.1] - 2026-12-23

Só corrige o painel: não há migração nem configuração nova desde a 0.7.0. Atualize a API e o
painel juntos.

### Corrigido

- "Buscar dados" mostra a capa de cada obra encontrada e a da obra escolhida. Antes, ela só
  aparecia depois de marcar "Importar a capa". Importar continua sendo uma escolha.

## [0.7.0] - 2026-12-23

O site aparece no Google e nos links compartilhados, mostra o que é lido, avisa dos próximos
capítulos e protege melhor as contas. **Obras adultas saem do ar ao atualizar** (veja abaixo).

### Google e links compartilhados

- Links de obras, capítulos e listas públicas enviados no WhatsApp, Discord ou X mostram
  capa, título e sinopse.
- `sitemap.xml`, `robots.txt` e dados estruturados para o Google. Rascunhos, obras adultas,
  capítulos, listas, perfis e páginas de conta ficam fora da busca.
- Na obra, no painel, a nova seção "Link" mostra a prévia e permite escrever título e
  descrição próprios.

### Estatísticas de leitura

- Nova página "Estatísticas" no painel: leituras por dia, obras e capítulos mais lidos,
  quantas leituras vão até o fim e, em cada obra, em qual capítulo as pessoas param. Também
  contas novas e assinaturas pagas, encerradas e devolvidas. Tudo com CSV.
- As leituras de visitantes, sem conta, agora também são contadas.
- São só somas por dia: nada diz quem leu. Os termos de uso explicam a contagem.
- Nova permissão `stats.view`, só do administrador no início.

### Calendário e sugestões

- Nova página "Calendário" com os capítulos dos próximos 7 dias e, na página da obra, a data
  do próximo capítulo. **Começa desligado em cada obra**: ligue em "Classificação", no
  cadastro dela. Aparecem o número e a data, sem o título.
- O início mostra "Para você", com o motivo de cada sugestão ("Porque você leu…"). Dá para
  desligar no perfil. Obras abandonadas não influenciam, e nada disso é usado em anúncios.

### Segurança das contas

- **Verificação em duas etapas**, opcional, com aplicativo autenticador e 10 códigos de
  recuperação: no perfil, para leitores, e em "Minha conta", no painel. Precisa da variável
  nova `TWO_FACTOR_KEY`, gerada por `api generate-two-factor-key`.
- Nova página "Segurança" no painel, para exigir as duas etapas de toda a equipe. **Começa
  opcional.** Nova permissão `security.manage`, só do administrador no início.
- Quem perdeu o celular e os códigos: em "Usuários", desligue as duas etapas da conta. Para o
  único administrador, `api reset-two-factor EMAIL` no servidor.
- E-mail quando a conta entra em um aparelho novo, e quando as duas etapas são ligadas ou
  desligadas.
- Quem ligar as duas etapas precisa do aplicativo Android desta versão: o anterior não sabe
  pedir o código.

### Obras adultas

- **Vêm desativadas.** Dá para cadastrá-las como rascunho, mas não publicar, e **as que já
  estavam publicadas saem do ar ao atualizar**, sem perder nada: voltam como estavam quando
  você liberar em "Segurança". Antes, a lei (ECA Digital) exige um serviço de verificação de
  idade, que o Mangytoons ainda não tem, e a orientação de um advogado.

### Corrigido

- No "Painel", abrir a tabela do gráfico em tela pequena deixava a página mais larga que a
  tela.

### Atualização a partir da 0.6.0

- Migrações aditivas, testadas num banco da 0.6.0 com dados; a 0.6.0 continua funcionando no
  banco migrado. Atualize a API antes ou junto dos frontends.
- **Num rollback, a 0.6.0 não conhece as proteções novas:** entra só com a senha, mesmo em
  contas com duas etapas, e volta a mostrar as obras adultas publicadas.
- Variável nova e opcional na API: `TWO_FACTOR_KEY`. Vazia, ninguém liga as duas etapas.
- Passos em `docs/operations/deploy.md`.

### Ainda não testado

- O aplicativo Android num celular.
- As prévias dentro do WhatsApp, Discord e X, e a indexação pelo Google, que dependem do site
  no ar.

## [0.6.0] - 2026-12-23

Cadastro de obras com dados do AniList e do MangaUpdates, e anúncios próprios e de rede.
Fontes, anúncios e rede **vêm desligados**.

### Dados das obras a partir de fontes públicas

- Em "Nova obra", "Buscar dados" preenche o formulário a partir do AniList ou do
  MangaUpdates, pelo nome ou pelo link: títulos, sinopse, tipo, situação, ano, gêneros,
  tags, autoria e, se você quiser, a capa. Nada é salvo antes de você conferir.
- Gêneros e tags comuns chegam em português. Os que não existem no catálogo só são criados
  se você marcar. Avisa quando a obra já foi importada ou parece já existir.
- A sinopse importada fica marcada "Falta traduzir", também na lista de obras.
- Obras já cadastradas podem ser ligadas a uma ou às duas fontes e comparadas campo a
  campo, "atual" e "novo". Nada vem marcado, e a obra só muda quando você salvar.
- A página da obra, no leitor, credita as fontes com link.
- Nova página "Fontes de dados" no painel. **As fontes começam desligadas**: cada uma tem
  regras próprias sobre uso comercial. Nova permissão `sources.manage`.

### Anúncios próprios

- Nova página "Anúncios" no painel: anunciante, imagem para computador e celular com
  prévia, link, período, lugares, gêneros e peso. Dá para pausar um ou desligar todos de uma
  vez. Quem cadastra confirma que o anúncio não é de apostas, bebidas, cigarro ou conteúdo
  adulto. Nova permissão `ads.manage`.
- No leitor, também no aplicativo: início, catálogo, página da obra e fim do capítulo.
  Sempre com a etiqueta "Publicidade", nunca entre as páginas nem na leitura offline, e sem
  empurrar o conteúdo ao carregar.
- Assinantes não veem anúncios, nem quem tem acesso de cortesia.
- A escolha usa só o lugar e o gênero da obra, nunca o perfil de quem lê.
- Exibições e cliques por dia, só em somas, com CSV para o anunciante.
- **Os anúncios começam desligados.** Os termos mudaram, porque diziam que não havia
  anúncios. Antes de ligar, peça a aprovação de um advogado e publique um aviso na Vitrine.

### Rede de anúncios (Google AdSense)

- Em "Anúncios", no painel: código da conta e, por lugar, só próprios, próprios primeiro ou
  só a rede. **Vem desligada** e também exige `ADSENSE_CLIENT` no servidor do leitor; o passo a
  passo está em `docs/operations/ads.md`.
- No leitor, nada do Google carrega antes de a pessoa aceitar, e dá para mudar de ideia no
  rodapé e no perfil. Os anúncios são sempre não personalizados. A rede fica fora da leitura,
  do login, da conta, do pagamento, das obras que não são de classificação livre e do
  aplicativo.

### Corrigido

- Desligar o push logo depois de abrir o aplicativo podia não valer: a confirmação do
  endereço, ainda em andamento, ligava de novo.

### Atualização a partir da 0.5.0

- Migrações aditivas, testadas num banco da 0.5.0 com dados; a 0.5.0 continua funcionando no
  banco migrado. Atualize a API antes ou junto dos frontends.
- Variável nova e opcional no leitor: `ADSENSE_CLIENT`. Vazia, nada do Google carrega.
- Passos em `docs/operations/deploy.md`.

### Ainda não testado

- O AdSense de verdade, que depende da aprovação do site pelo Google.
- O aplicativo Android num celular.

## [0.5.0] - 2026-12-22

Reúne as versões de teste rc.1, rc.2 e rc.3, descritas abaixo: listas públicas e em
grupo, respostas nos comentários, perfis, avisos por push e e-mail, assinaturas com Pix e
leitura offline. Além delas:

### Aplicativo Android

- O leitor como aplicativo, com push, leitura offline e as mesmas telas. Abre sem
  internet. Não vende assinaturas; quem já assina tem o acesso normal.
- **Ainda não foi testado num celular de verdade**, só num emulador, e não está na Play
  Store. Como gerar e instalar: `docs/frontend/android.md`.

### Atualização a partir da 0.4.0

- Nove migrações, todas compatíveis com a 0.4.0. Num rollback, porém, a 0.4.0 não conhece
  o acesso antecipado e abre esses capítulos para todos.
- **Na primeira hora, eventos de segurança com mais de seis meses são apagados.**
- As listas públicas vêm ligadas; pagamentos, push e e-mail diário, desligados.
- Variáveis novas, todas opcionais: `PUSH_PRIVATE_KEY`, `PUSH_CONTACT`, `PAYMENTS`,
  `MERCADO_PAGO_ACCESS_TOKEN`, `MERCADO_PAGO_WEBHOOK_SECRET` e `API_PUBLIC_URL`.
- Para usar o aplicativo, acrescente `https://localhost` a `CORS_ALLOWED_ORIGINS`.
- **Antes da primeira cobrança real, um advogado precisa aprovar os termos.**
- Passo a passo: `docs/operations/deploy.md`.

## [0.5.0-rc.3] - 2026-12-22

Versão de teste, com avisos por push e e-mail, assinaturas com Pix e leitura offline.

### Assinaturas com Pix

- Leitor: página "Assinatura", para comprar dias de acesso com Pix, ver as compras e
  desistir em até 7 dias, com devolução. A renovação é opcional: o próximo Pix é preparado
  5 dias antes do fim, com aviso, e a pessoa confirma o pagamento.
- Leitor: capítulos novos podem sair antes para assinantes e depois ficar grátis para
  todos. A lista e o leitor mostram quando.
- Painel: página "Assinaturas", com vendas, devoluções, planos, cortesias e dados de
  quem vende. Nova permissão `billing.manage`, só para administradores.
- Painel: acesso antecipado por obra, que exige confirmar a autorização do titular, e
  "Liberar para todos" por capítulo.
- Os pagamentos vêm desligados. Há um modo simulado para testes.

### Leitura offline

- Leitor: assinantes baixam capítulos na página da obra e leem sem internet. A página
  "Downloads" mostra o espaço usado e apaga. Cada download dura 30 dias e some ao sair da
  conta ou quando a assinatura termina.
- Leitor: o progresso de vários capítulos lidos sem internet é enviado quando ela volta.
- Painel: "Proibir downloads" em cada obra, na aba "Dados".

### Privacidade

- Leitor: em "Seus dados", no perfil, baixar uma cópia de tudo e excluir a conta.
- Termos de uso e privacidade reescritos: quem responde pelo site, idade, denúncias,
  assinatura, que dados guardamos e por quê. **Precisam da aprovação de um advogado
  antes da primeira cobrança real.**
- Registros de acesso (IP e navegador) e sessões encerradas são apagados depois de seis meses.

### Avisos por push e e-mail

- Leitor: escolher, em "Notificações" no perfil, onde receber cada aviso (capítulos
  novos, respostas, listas de quem segue): sino, push ou e-mail. Push e e-mail vêm
  desligados.
- Leitor: o push chega mesmo com o site fechado e termina ao sair da conta naquele
  aparelho. No iPhone e no iPad, só com o site na tela de início.
- Leitor: o e-mail é um resumo por dia, perto das 8h de Brasília, só depois de
  confirmar o endereço, com um link para parar sem precisar entrar.
- Painel: página "Envios", com a situação do push e do e-mail, o que falhou, novo
  envio e e-mail de teste. Nova permissão `deliveries.manage`, só para administradores.

### Atualização

- Uma migração compatível com a 0.5.0-rc.2: `push_subscriptions`,
  `email_settings`, `deliveries` e a coluna `in_bell` em `notifications` e `user_notices`.
- Outra, também compatível: tabelas das assinaturas e a coluna `free_at` em `chapters`.
- E outra: a coluna `downloads_allowed` em `works`, ligada por padrão.
- **Na primeira hora depois de atualizar, eventos de segurança com mais de seis meses
  são apagados.** Se precisar deles, faça uma cópia antes.
- Novas variáveis opcionais: `PUSH_PRIVATE_KEY`, gerada por `api generate-push-key`,
  e `PUSH_CONTACT`. Sem a chave, não há push.
- Novas variáveis dos pagamentos: `PAYMENTS` (padrão `disabled`), `MERCADO_PAGO_ACCESS_TOKEN`,
  `MERCADO_PAGO_WEBHOOK_SECRET` e `API_PUBLIC_URL`.
- API: `NotificationTopic` ganhou `NEW_CHAPTER`, e `NotificationChannel`, `PUSH` e `EMAIL`.

## [0.5.0-rc.2] - 2026-12-22

Versão de teste, com perfis públicos, listas em grupo e comentários em listas.

### Perfis e pessoas

- Leitor: perfil público, desligado até a pessoa ligar. Mostra o nome de exibição
  e só o que ela escolher: texto curto, listas públicas e desde quando lê. E-mail,
  nome de usuário e histórico nunca aparecem.
- Leitor: seguir pessoas, com aviso quando publicarem uma lista, e bloquear a
  partir do perfil, de um comentário ou de uma lista. Quem foi bloqueado não abre
  o perfil, não segue e não responde aos comentários de quem bloqueou.
- Painel: aba "Perfis" em "Relatos", com os que têm palavra proibida, que esperam
  aprovação, e os denunciados.

### Listas em grupo e comentários

- Leitor: convidar pessoas para editar uma lista, com um link que vale por 7 dias
  e pode ser cancelado. Quem criou remove participantes, e qualquer um pode sair.
  Edições ao mesmo tempo não se perdem.
- Leitor: comentários nas listas públicas, com as regras e a moderação dos
  capítulos. Quem criou a lista pode desligá-los.
- Painel: a fila de comentários mostra também os das listas.

### Atualização

- Duas migrações novas, compatíveis com a 0.5.0-rc.1: `profiles`, `profile_reports`,
  `follows`, `user_blocks` e a coluna `reading_lists.announced_at`; `list_members`,
  `list_invites` e as colunas `reading_lists.comments_enabled` e `comments.list_id`.
- Nenhuma variável de ambiente nova.
- API: em `ModeratedComment`, os campos do capítulo e da obra agora podem ser `null`.

## [0.5.0-rc.1] - 2026-12-22

Versão de teste, com as quatro primeiras partes da 0.5.

### Listas

- Leitor: listas de obras feitas por cada pessoa. O botão "Adicionar a uma lista"
  fica na página da obra; a aba "Listas" da biblioteca reúne todas, e cada uma tem
  sua página para organizar, editar e excluir. Até 50 listas por conta e 200 obras
  por lista.
- Leitor: a lista nasce privada e pode ser tornada pública, com link para
  compartilhar. Listas de outras pessoas podem ser denunciadas.
- Palavra proibida no nome ou na descrição: a lista só é publicada depois de
  aprovada. Quem criou recebe a resposta nas notificações.
- Leitor: página "Coleções", com as escolhas da equipe e as listas públicas, por
  mais recentes ou mais curtidas e com busca pelo nome. Dá para curtir listas; as
  curtidas ficam na biblioteca. A página da obra mostra onde ela aparece.
- Painel: em "Vitrine", copiar uma lista pública para uma coleção, com crédito a
  quem a criou.
- Painel: aba "Listas" em "Relatos" para aprovar, recusar, ocultar e restaurar, e
  opção para desligar as listas públicas do site.

### Comentários

- Leitor: aviso nas notificações quando alguém responde ao seu comentário, que
  abre direto na conversa. Pode ser desligado no perfil.
- Painel: quem modera desliga e religa os comentários de uma obra na fila ou em
  "Regras", sem precisar de acesso às obras.

### Atualização

- Quatro migrações novas, compatíveis com a 0.4.0:
  - `reading_lists` e `reading_list_works`;
  - as colunas de publicação e moderação das listas, `list_reports`,
    `user_notices` e a coluna `comment_settings.lists_enabled`;
  - `list_likes`, as colunas de busca e curtidas das listas e a coluna
    `collections.credit_user_id`;
  - `notification_preferences` e a coluna `user_notices.comment_id`.
- Nenhuma variável de ambiente nova.

## [0.4.0] - 2026-12-22

### Avaliações e desempenho das obras

- Leitores dão nota de 1 a 10 às obras de que já leram um capítulo até o fim, e
  podem mudar ou remover a nota. A média aparece na obra e nos cartões a partir
  de 5 notas.
- Catálogo: ordenação "Mais bem avaliadas", que compensa obras com poucas notas.
- Painel: aba "Desempenho" na obra, com leitores por capítulo, onde as pessoas
  param de ler, favoritos, biblioteca e distribuição das notas.
- Painel no celular: tabelas sem colunas ordenáveis não deixam mais um cabeçalho
  vazio para leitores de tela.

### Vitrine

- Painel: página "Vitrine" para escolher e ordenar os destaques do início, criar
  coleções de obras e publicar avisos com início e fim. Sem destaques escolhidos,
  o início continua mostrando as obras mais populares.
- Leitor: coleções no início, cada uma com sua página (`/colecoes/:slug`), e faixa
  de aviso que pode ser fechada.
- Permissão nova `showcase.manage`, dada aos cargos Administrador e Editor.

### Comentários

- Leitor: comentários por capítulo, abertos no fim do capítulo e nos ajustes de
  leitura, com um nível de resposta, marca de spoiler, edição e exclusão do
  próprio texto e denúncia. Só texto: links não ficam clicáveis. Até 10 envios
  a cada 5 minutos por conta.
- Painel, em "Relatos": fila com comentários denunciados ou com palavras
  proibidas, que podem ser mantidos, marcados como spoiler, ocultos, restaurados
  ou excluídos; suspensão de quem comenta; lista de palavras proibidas. Tudo vai
  para a auditoria, sem o texto dos comentários.
- Os comentários podem ser desligados em uma obra ou no site todo, sem apagar o
  que foi escrito. **Eles vêm ligados**: para começar sem eles, desligue em
  "Relatos", na aba "Regras".
- Os termos de uso ganharam as regras de convivência.
- Permissão nova `comments.moderate`, dada aos cargos Administrador e Moderador.

### Relatos de problemas

- Leitor: "Relatar problema" no fim do capítulo e nos ajustes de leitura (página
  faltando, fora de ordem, ilegível ou outro), já com a página atual. Quem
  relatou recebe um aviso no sino quando o problema é resolvido.
- Painel: página "Relatos", com os problemas agrupados por capítulo, link para o
  editor e as ações resolver, recusar e reabrir. O menu mostra quantos estão
  abertos.
- Permissão nova `reports.manage`, dada aos cargos Administrador, Editor e
  Moderador.

### Atualização

- Quatro migrações novas, compatíveis com a 0.3.1:
  - `ratings` e as colunas de totais em `works`;
  - `featured_works`, `collections`, `collection_works` e `announcements`;
  - `reports`;
  - `comments`, `comment_reports`, `banned_words`, `comment_suspensions`,
    `comment_settings` e a coluna `works.comments_enabled`.
- Nenhuma variável de ambiente nova.

## [0.3.1] - 2026-12-22

Visualizador ajustado à tela, telas de celular mais folgadas e paleta nova. Sem
migrações nem variáveis de ambiente novas; a API não mudou.

### Cores

- Paleta nova nos três temas: fundos e cinzas sem o tom arroxeado, sépia com tom
  de papel em vez de amarelo, e o mesmo magenta com texto branco em todos eles.
- O vermelho das ações de exclusão não se confunde mais com a cor da marca.
- Ícones do site e do aplicativo instalado acompanham o novo magenta.

### Leitor

- A barra superior não cobre mais o início da página ao abrir o capítulo, em
  nenhum modo; ela só passa por cima das páginas com a tela rolada.
- Nos modos página a página, página dupla e horizontal, a barra inferior também
  não cobre mais o pé da página.
- A largura máxima da coluna vale para todos os ajustes de página do modo
  vertical e também amplia imagens pequenas.
- As páginas se ajustam ao espaço real da tela, sem rolagem lateral no celular.
  No modo horizontal, páginas maiores que a tela podem ser roladas.
- No modo página a página, a página seguinte abre no topo.
- Telas estreitas (a partir de 320 px): o título do capítulo aparece inteiro, o
  destaque do início e a página da obra usam a largura toda, e o catálogo, a
  biblioteca e o perfil foram reorganizados.

### Painel

- No celular, as tabelas viram cartões, com o nome de cada campo ao lado do valor.
- Taxonomias, Autores, Cargos e Auditoria não rolam mais a página para o lado, e
  os filtros usam a largura toda.

## [0.3.0] - 2026-12-22

Publicação agendada, importação de capítulos em lote e notificações para os
leitores ([`plano-v0.3.md`](plano-v0.3.md)).

### Atualização

- Migrações novas, compatíveis com a 0.2.0: `chapters.scheduled_at`,
  `notifications` e `notification_mutes`.

- O job `migrate` aceita um banco com migrações mais novas que a versão em uso.
  Antes ele falhava, e o rollback da API não subia. Para voltar à 0.2.0, veja a
  exceção em [Rollback](docs/operations/deploy.md#rollback).

### Notificações de novos capítulos

- Quem tem a obra como "Lendo" ou nos favoritos é avisado na primeira publicação
  de cada capítulo, imediata ou agendada. Sino com contagem no cabeçalho, painel
  com os recentes e página "Notificações" (`/notificacoes`), com os capítulos da
  mesma obra agrupados por dia.
- Ler o capítulo marca o aviso como lido; também há "Marcar tudo como lido" e
  "Silenciar avisos" na página da obra. Os avisos são apagados após 90 dias.
- API: `myNotifications`, `unreadNotificationCount`, `markNotificationsRead`,
  `markAllNotificationsRead`, `setWorkMuted` e
  `WorkViewerState.notificationsMuted`.

### Importação em lote

- Página "Importar capítulos" da obra: aceita arquivos ZIP (cada pasta é um
  capítulo) e CBZ, abertos no próprio navegador. Número, título e volume são
  deduzidos dos nomes e conferidos numa tabela antes do envio.
- Quedas de conexão são repetidas sozinhas e "Tentar novamente" continua de onde
  parou, sem páginas duplicadas. Os capítulos entram como rascunho e podem ser
  publicados ou agendados com intervalo (por exemplo, um por semana).
- API: `uploadPages` aceita `expectedPageCount`, que torna o envio seguro para
  repetir.

### Publicação agendada

- Capítulos podem ser agendados no editor ("Agendar", "Reagendar" e "Cancelar
  agendamento"). Continuam como rascunho, invisíveis para os leitores, até a API
  publicá-los na hora marcada (verificação a cada 30 s, segura com várias
  réplicas; os atrasados saem quando a API volta).
- Selo "Agendado para…" no editor e na lista de capítulos, e "Próximas
  publicações" no painel inicial.
- API: `scheduleChapter`, `unscheduleChapter`, `Chapter.scheduledAt` e
  `adminDashboard.upcomingChapters`. Métricas e alertas da tarefa de publicação.
- A API encerra de forma limpa com `SIGTERM` (`docker stop`), não só com Ctrl+C.

### Segurança

- Ferramentas dos frontends atualizadas (Vitest 5, `vue-tsc` 3) e `minimatch`
  corrigido via `overrides`: `npm audit` sem vulnerabilidades. Nenhuma delas
  chegava ao pacote servido aos usuários.

### Desenvolvimento

- `scripts/dev-reader.sh` e `scripts/dev-admin.sh` reinstalam as dependências
  quando o `node_modules` está incompleto (antes só quando não existia).
- Scripts de `scripts/` com permissão de execução.
- A regressão visual repete uma captura que falhou até duas vezes, por causa do
  ruído no desenho dos `<select>` nativos; mudanças reais falham em todas.

## [0.2.0] - 2026-12-21

Redesenho completo do leitor e do painel ([`plano-melhorias.md`](plano-melhorias.md))
e os riscos conhecidos da 0.1.0 resolvidos.

### Atualização

- Duas migrações novas, compatíveis com a 0.1.0: `media.variants` (cópias
  reduzidas das capas) e `session_refresh_history` (reuso de refresh token).
- Depois do deploy, rode uma vez `docker compose run --rm migrate media-variants`
  para gerar as cópias das capas já enviadas.
- Nenhuma variável de ambiente nova.

### Segurança

- Reuso de refresh token: apresentar de novo um token já trocado (mais de 30 s
  depois) revoga a sessão inteira, com evento `refresh_token_reused` e registro
  `session.refresh_reused` na auditoria. Dentro de 30 s só falha (duas abas
  renovando juntas), e o cliente passa a adotar a sessão que outra aba gravou em
  vez de sair.
- SQLx 0.9: consultas montadas dinamicamente passam por `AssertSqlSafe` (os
  valores continuam sempre em parâmetros) e o `rsa` saiu do `Cargo.lock`, com a
  exceção correspondente removida de `.cargo/audit.toml`. Rust mínimo: 1.94.

### Leitor

- Nova identidade: logotipo, favicon, ícones de app (PWA) e manifesto.
- Cabeçalho redesenhado: navegação principal, busca com sugestões (obras e
  "ver todos os resultados") navegável por teclado, menu da conta com avatar e
  menu de tema; no tablet a busca abre em diálogo e, no celular, o cabeçalho
  ocupa uma linha só (56 px) e a navegação vai para uma barra inferior fixa.
- Tema escuro como padrão para novos visitantes, com a opção "Sistema" (segue o
  sistema operacional) além de claro, escuro e sépia.
- Rodapé com links úteis e as novas páginas "Sobre" e "Termos de uso".
- Início redesenhado: carrossel de destaques (capa desfocada ao fundo, sinopse,
  "Ler agora"/"Continuar"; pausa com foco, mouse ou botão e fica parado com
  movimento reduzido), trilhas horizontais com arraste e botões
  anterior/próximo ("Continuar lendo" com barra de progresso, "Novos
  capítulos", "Recomendados", "Populares", um gênero em destaque) e atalhos
  "Explorar por gênero".
- Cartões de obra com selo de tipo, selo "Novo" (capítulo nas últimas 48 h),
  situação, progresso de leitura, elevação no hover e foco visível; variantes
  pôster, larga e compacta. O nome do link do cartão é só o título.
- Catálogo com filtros numa barra lateral recolhível (desktop) ou numa gaveta
  (celular e tablet), contagem de filtros ativos, chips removíveis e "Limpar
  tudo", ordenação compacta, alternância grade/lista (guardada na URL),
  skeletons no carregamento e estado vazio com saída. Ids de gênero inválidos
  em links antigos são ignorados em vez de quebrar a busca.
- Página da obra redesenhada: banner com a capa desfocada, capa grande, selos
  (tipo, situação, ano, classificação, direção de leitura), títulos
  alternativos recolhíveis, autoria e arte como links para o catálogo, menu de
  biblioteca com o status atual, favorito em botão de ícone, compartilhar
  (copia o link; no celular abre o compartilhamento do sistema), sinopse com
  "Ler mais", gêneros e tags que filtram o catálogo e "Obras parecidas".
  Métricas zeradas (ex.: "0 favoritos") não aparecem.
- Lista de capítulos com marcas de lido, novo e do capítulo atual (com a página
  onde parou), campo para ir a um número ou achar um título, ordenação (mais
  recentes primeiro por padrão), grupos por volume e data completa ao passar o
  mouse na data relativa.
- Catálogo aceita filtrar por autor/arte e por tag (links da página da obra).
- Visualizador de capítulos imersivo: barras translúcidas sobre a página que
  somem após alguns segundos parado ou ao rolar para frente e voltam com o
  mouse, toque no centro, `M` ou foco do teclado (continuam alcançáveis por
  Tab); linha fina de progresso sempre visível; aparência própria (escuro por
  padrão, claro, sépia ou igual ao site); modo "Página dupla" (capa sozinha e
  depois pares, em telas largas na horizontal); ajuste "Página inteira" que
  mostra a página toda na tela; largura máxima da coluna no modo vertical.
- Ajustes de leitura numa gaveta que não bloqueia a página (as mudanças aparecem
  na hora), com controles segmentados; atalhos de teclado (`?` mostra a lista,
  `S` ajustes, `F` tela cheia, `+`/`−` zoom) e dica das zonas de toque no
  primeiro uso dos modos paginados.
- Controle deslizante mostra o número da página ao arrastar; página que falha
  ao carregar tem "Tentar novamente" só para ela (renova os links das imagens).
- Fim do capítulo com a capa da obra e o próximo capítulo; opção de abrir o
  próximo sozinho com contagem regressiva de 5 s que pode ser cancelada.
- Conteúdo de demonstração (seed) com capas e páginas geradas proceduralmente:
  título legível, composição por obra e páginas em quadros.
- Biblioteca redesenhada: seções (Biblioteca, Favoritos, Histórico) com
  contagem, filtros de status como chips com contagem, ordenação (atualizadas
  por você, capítulo mais recente, título), cartões com onde você parou ("Cap. 2
  de 5"), progresso e selo de capítulo novo; histórico agrupado por dia (Hoje,
  Ontem, data) com capa e barra de progresso; "Limpar histórico" pede
  confirmação num diálogo; estados vazios com caminho para o catálogo.
- Perfil em cartões: identidade com avatar de iniciais, estatísticas de
  leitura, conta, segurança (troca de senha com medidor de força),
  preferências de leitura deste navegador (tema do site, modo padrão, cores no
  leitor, avanço automático) e sessões ativas por aparelho; confirmações em
  diálogo e retorno por notificações.
- Entrar, criar conta, recuperar e redefinir senha em layout dividido (arte da
  marca e formulário; no celular, uma faixa da marca acima): mostrar/ocultar
  senha, medidor de força alinhado à política (10 a 128 caracteres, letras com
  números ou símbolos), erros em português por campo com foco no primeiro e
  mensagem clara para credenciais erradas (antes aparecia "Invalid input").
- O botão da conta no cabeçalho tem o nome visível como nome acessível.
- Capas com `srcset` (cópias de 160, 320 e 640 px) e `sizes` por contexto;
  capa principal com prioridade alta, as 6 primeiras do catálogo sem atraso e
  fundos desfocados e miniaturas com a menor cópia.
- Esqueleto do cabeçalho no HTML inicial e tema salvo aplicado antes da
  primeira pintura (sem piscar o tema do sistema); `preconnect` para a API e o
  storage de mídia; o rodapé não "pula" mais quando o conteúdo chega.
- Fade curto entre páginas e anúncio do título da nova página para leitores de
  tela; contorno nos itens destacados no alto contraste do Windows.
- App instalável (PWA leve): service worker que guarda só arquivos estáticos
  da própria origem (build com hash, ícones, fontes) e abre a casca do app sem
  rede; API e mídia assinada nunca passam pelo cache.
- Sem rolagem lateral a 400% de zoom: abaixo de 360 px o "Entrar" fica só na
  barra inferior. Título "Resultados" (oculto) no catálogo, para a hierarquia
  de títulos.

### Painel administrativo

- Barra lateral com ícones em grupos (Conteúdo, Pessoas, Sistema), recolhível
  (lembrada por navegador) e em gaveta no celular e tablet.
- Barra superior com trilha de navegação, pesquisa rápida (`Ctrl K`/`⌘K`) de
  seções, obras e usuários por teclado, menu de tema (Sistema, Claro, Escuro) e
  menu da conta com o cargo por extenso ("Administrador" em vez de "admin").
- Painel inicial: indicadores com ícone, variação contra o período anterior e
  link para a lista correspondente (a lixeira abre direto na aba); gráfico de
  leitores ativos por dia com eixo, valor do dia no hover e pelas setas, tabela
  e estado "Sem leitores no período"; obras mais lidas com capa; filtro de
  período segmentado.
- Nova tabela de dados em obras, usuários, auditoria e no painel: cabeçalho
  fixo, ordenação pelo cabeçalho, densidade compacta, seleção com barra de
  ações, skeleton e estados vazios com ícone; links sem sublinhado até o hover.
- A trilha substitui os links "← Voltar" das páginas de detalhe.
- Formulário da obra em seções com âncoras (Informações, Classificação,
  Créditos, Capa) e pré-visualização ao vivo do cartão e do topo da página como
  o leitor verá; gêneros, categorias, tags, autoria e arte num campo de busca
  com seleção múltipla (chips, teclado e criação rápida de termos e pessoas);
  barra de salvar fixa que aparece com alterações (Salvar/Descartar) e aviso ao
  sair sem salvar; capa por arrastar e soltar com prévia em 2:3, aviso de
  recorte, e envio junto com "Salvar" (também ao criar a obra).
- Editor de capítulo: envio de páginas por arrastar e soltar com progresso por
  arquivo; grade de miniaturas reordenável arrastando ou pelo teclado (Espaço
  pega, setas movem, Espaço solta, Esc cancela; cada movimento é anunciado);
  substituir ou remover cada página; pré-visualização no modo vertical do
  leitor; lista "Antes de publicar" que mantém "Publicar" desativado até haver
  páginas, ordem e dados salvos e nenhum envio pendente.
- Autores e artistas, gêneros/categorias/tags e cargos com a nova tabela e
  edição em diálogo; volumes renomeados num diálogo (antes, `prompt` do
  navegador); capítulos, histórico, sessões e eventos de segurança com a nova
  tabela.

### API

- `adminDashboard(days)` aceita até 180 dias (para comparar 90 dias com os 90
  anteriores) e `topWorks` traz `cover`.
- Capas ganham cópias JPEG reduzidas no envio (`Image.variants`), apagadas
  junto pelo `media-gc`; `api media-variants` gera as das capas antigas.
- `myLibrary` aceita `sort: LibrarySort` (`UPDATED_DESC`, padrão;
  `LATEST_CHAPTER`; `TITLE_ASC`) com paginação por cursor em cada ordem.

### Design system

- Nova camada compartilhada `packages/ui` (Nuxt layer) usada pelo leitor e pelo
  painel: tokens de cor (claro, escuro e sépia), tipografia, espaçamento, raios,
  sombras e animações; fontes Inter e Bricolage Grotesque servidas pelo próprio
  app; componentes acessíveis (botões, campos, selos, chips, cartões, skeleton,
  estado vazio, diálogo, gaveta, menu, abas, tooltip e notificações) com Reka UI e
  ícones Lucide.
- O painel passa a usar a mesma paleta do leitor.
- Galeria dos componentes em `/_ui` (desenvolvimento e testes).
- `UiDataTable` (ordenação, densidade, seleção, skeleton e estado vazio).
- `UiMultiCombobox` (seleção múltipla com busca, chips e criação opcional).
- `srcsetOf`/`smallestUrl` para imagens responsivas; transição de página;
  regras de `forced-colors`; guia em `docs/frontend/design-system.md`.
- `UiLogo`; `UiMenu` com itens marcáveis e títulos de seção; `UiDialog` com
  posicionamento no topo; `UiDrawer` não modal (`:modal="false"`).
- Stylelint recusa cores, raios, sombras, fontes e z-index fora dos tokens.
- Teste de contraste WCAG AA dos tokens e axe da galeria nos três temas.
- Regressão visual com Playwright em contêiner, com dados gravados, para a galeria
  e as telas principais em celular, tablet e desktop.

## [0.1.0] - 2026-12-21

Primeira versão (MVP).

### Leitor

- Catálogo com busca, filtros por gênero, categoria, tag, tipo, status e
  classificação indicativa.
- Página da obra, com capítulos.
- Biblioteca com estados de leitura, favoritos, histórico e progresso
  sincronizado entre dispositivos.
- Visualizador nos modos vertical e paginado, com direção LTR ou RTL e temas claro,
  escuro e sépia.
- Cadastro, login, recuperação de senha, perfil e sessões.

### Painel administrativo

- Dashboard com indicadores e atividade.
- Obras: criação e edição, capa, criadores e taxonomias, publicação, arquivamento,
  lixeira e restauração em massa.
- Capítulos e volumes: rascunho e publicação, envio de páginas em lote,
  reordenação e histórico.
- Usuários, cargos e permissões, suspensão e encerramento de sessões.
- Auditoria de todas as operações administrativas.

### API

- GraphQL (Axum, async-graphql, SQLx/PostgreSQL), com:
  - paginação por cursor e erros padronizados;
  - limites de profundidade, complexidade e taxa;
  - dataloaders.
- Mídia em storage S3 compatível, com URLs assinadas e validação de imagens.
- Sessões com tokens opacos rotativos e senhas Argon2id.
- Permissões granulares e trilha de auditoria.
- Métricas Prometheus, cabeçalhos de segurança, health e readiness.

### Operação

- Imagens de produção, stack com proxy HTTPS, migrações no deploy, backups com
  teste de restauração, alertas, smoke test e documentação de deploy, rollback e
  recuperação.
- CI com testes Rust e frontends, auditoria de dependências, E2E e
  acessibilidade.

[Não publicado]: ../../compare/v0.12.3...HEAD
[0.12.3]: ../../compare/v0.12.2...v0.12.3
[0.12.2]: ../../compare/v0.12.1...v0.12.2
[0.12.1]: ../../compare/v0.12.0...v0.12.1
[0.12.0]: ../../compare/v0.11.0...v0.12.0
[0.11.0]: ../../compare/v0.10.1...v0.11.0
[0.10.1]: ../../compare/v0.10.0...v0.10.1
[0.10.0]: ../../compare/v0.9.0...v0.10.0
[0.9.0]: ../../compare/v0.8.1...v0.9.0
[0.8.1]: ../../compare/v0.8.0...v0.8.1
[0.8.0]: ../../compare/v0.7.2...v0.8.0
[0.7.2]: ../../compare/v0.7.1...v0.7.2
[0.7.1]: ../../compare/v0.7.0...v0.7.1
[0.7.0]: ../../compare/v0.6.0...v0.7.0
[0.6.0]: ../../compare/v0.5.0...v0.6.0
[0.5.0]: ../../compare/v0.4.0...v0.5.0
[0.5.0-rc.3]: ../../compare/v0.5.0-rc.2...v0.5.0-rc.3
[0.5.0-rc.2]: ../../compare/v0.5.0-rc.1...v0.5.0-rc.2
[0.5.0-rc.1]: ../../compare/v0.4.0...v0.5.0-rc.1
[0.4.0]: ../../compare/v0.3.1...v0.4.0
[0.3.1]: ../../compare/v0.3.0...v0.3.1
[0.3.0]: ../../compare/v0.2.0...v0.3.0
[0.2.0]: ../../compare/v0.1.0...v0.2.0
[0.1.0]: ../../releases/tag/v0.1.0
