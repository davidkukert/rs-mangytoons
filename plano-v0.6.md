# Plano da v0.6: importar dados de obras e anúncios

**Objetivo:** cadastrar uma obra em segundos, a partir de bases públicas, e abrir uma segunda forma de receita com anúncios próprios e, se você quiser, de uma rede como o Google AdSense.

> **Situação:** aprovado em 2026-12-22. Fases 1 a 6 concluídas em 2026-12-23, faltando só a tag da versão. Na Fase 5, a regra do site não é uma lista de endereços do Google, que ele não aceita, e sim um código novo a cada visita, só no início, no catálogo e nas obras.

## Fase 1: Importar os dados de uma obra
- **Painel:** em "Nova obra", botão "Buscar dados": você **escolhe a fonte** (AniList ou MangaUpdates), procura pelo nome ou pelo link e vê os resultados com título, tipo, ano e situação.
- **Painel:** ligar e desligar cada fonte; só as ligadas aparecem na escolha. Se uma estiver fora do ar, dá para buscar na outra.
- Traz, conforme o que cada fonte oferece, título, títulos alternativos, sinopse, tipo, situação, país, idioma, ano, sentido de leitura, gêneros, tags, autores e artistas. **Nada é salvo antes de você conferir**, e a obra nasce como rascunho.
- Gêneros, tags e criadores são ligados aos que já existem; os que faltam aparecem numa lista para você escolher quais criar. Os gêneros comuns já vêm traduzidos.
- A sinopse costuma vir em inglês e fica marcada "falta traduzir". Conteúdo adulto já vem com a classificação "adulto".
- **Capa:** opção "Importar a capa", desmarcada por padrão, com prévia. A imagem é copiada para o seu armazenamento e passa pelas mesmas verificações de um envio comum; dá para trocá-la depois.
- Avisa se a obra já foi importada ou se existe uma com título parecido.

## Fase 2: Atualizar obras já cadastradas
- **Painel:** ligar uma obra existente a uma ou mais fontes, escolher de qual atualizar e comparar campo a campo, "atual" e "novo", escolhendo o que trocar. Nunca sobrescreve sozinho; tudo vai para a auditoria.
- **Leitor:** crédito com link para cada fonte usada na página da obra.

## Fase 3: Anúncios próprios, no painel
- **Painel:** nova página "Anúncios": anunciante, imagem para computador e celular, texto alternativo, link, período, posições e peso. Dá para pausar, ver uma prévia e desligar todos de uma vez. Nova permissão `ads.manage`, com auditoria.
- Posições: início, catálogo, página da obra e fim do capítulo. **Nunca entre as páginas da leitura**, nem em janelas que abrem sozinhas.

## Fase 4: Anúncios no leitor e resultados
- **Leitor:** sempre com a etiqueta "Publicidade", sem empurrar o conteúdo ao carregar, também no aplicativo Android. Não aparecem na leitura offline.
- A escolha dos anúncios próprios usa só a posição e o gênero da obra, **nunca o perfil da pessoa**. O ECA Digital (Lei 15.211/2025) proíbe usar perfis para direcionar anúncios a crianças e adolescentes.
- **Painel:** exibições e cliques por dia, somados, sem guardar quem viu; relatório em CSV para o anunciante.
- **Termos:** hoje dizem "não mostramos anúncios". Reviso o texto, que também precisa passar pelo advogado, e aviso os leitores.

## Fase 5: Rede de anúncios (Google AdSense)
- **Painel:** ligar a rede, informar o código da conta e escolher, por posição: só próprios, só rede, ou próprios primeiro e a rede quando não houver nenhum. Vem **desligada**.
- **Leitor:** a rede só carrega depois que a pessoa aceitar, com opção de mudar de ideia no perfil e no rodapé. Quem recusar vê só os próprios.
- Peço sempre anúncios **não personalizados**, para todos, porque menores podem usar o site. A rede não carrega em obras adultas, na leitura, no login nem nas páginas de conta e pagamento.
- **Segurança:** as regras do site só se abrem para os endereços do Google com a rede ligada. Mesmo assim, código de terceiros passa a rodar no site; a documentação explica o risco.
- **Aplicativo Android:** só anúncios próprios. Anúncios do Google em aplicativos seguem outras regras e ficam para depois.
- **Depende de você:** conta no AdSense e aprovação do site pelo Google. Até lá, testo com uma rede falsa.

## Fase 6: Release v0.6.0
- Documentação, changelog, testes de atualização a partir da 0.5.0, tag e imagens. Peço sua confirmação antes da tag.

## Decisões para você (sigo a recomendação se não comentar)
- **Fontes (decidido):** mais de uma, com escolha na hora de cadastrar ou importar. Começo com estas duas, ambas desligadas até você ligar:
  - **AniList:** testei, e a busca funciona sem cadastro. É grátis para serviços que faturam **menos de US$ 150 por mês**; acima disso, exige licença. Proíbe copiar a base em massa, por isso a importação é de uma obra por vez. Também proíbe serviços concorrentes de listas e acompanhamento: como o site tem biblioteca e listas, **escreva para contact@anilist.co antes de usar no ar**.
  - **MangaUpdates:** desencoraja o uso comercial, mas não o proíbe. Exige crédito e também proíbe a cópia em massa. Ainda não testei a busca.
- **Outras fontes:** o MangaBaka pode entrar depois, se você obtiver a licença comercial dele. O MangaDex fica fora: não aceita sites com anúncios ou serviços pagos.
- **Capas (decidido):** a importação é permitida. Os termos que li não dão direito sobre as imagens, então a tela lembra de usar só capas que você tem autorização para publicar.
- **Tipo de anúncio (decidido):** próprios, vendidos por você ou de programas de afiliados, e também de rede, começando pelo Google AdSense. O código permitirá acrescentar outras redes.
- **Assinantes não veem anúncios (decidido):** nem próprios, nem de rede. Vale também para quem tem acesso de cortesia, e aparece como benefício na página de assinatura.
- **Anúncios proibidos (decidido):** apostas, bebidas, cigarro e conteúdo adulto, porque menores podem usar o site. Nos próprios, quem cadastra escolhe a categoria e confirma que o anúncio não é de um desses tipos; o sistema não analisa a imagem. Na rede, o bloqueio é feito por você na conta do AdSense; deixo o passo a passo.

## Como será feito
- Commits direto na `main`, só avançando com o CI verde. Migrações apenas aditivas, compatíveis com a 0.5.0.
- Os testes usam cópias falsas das fontes, sem depender da internet. Em cada fase: permissões, E2E, acessibilidade, telas de 320 px e os três temas.

**Fora desta versão:** importar capítulos ou páginas de outros sites, importação em massa, anúncios de rede no aplicativo e anúncios em vídeo.
