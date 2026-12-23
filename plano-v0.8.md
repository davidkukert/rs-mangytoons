# Plano da v0.8: leitura leve no celular e aplicativo pronto para distribuir

**Objetivo:** gastar menos internet para ler, achar obras mesmo digitando errado e deixar o aplicativo Android pronto para sair do seu celular e chegar aos leitores.

> **Situação:** aprovado em 2026-12-23. Fases 1 a 3 concluídas; na 4, falta testar o aplicativo assinado no celular.

## Fase 1: Páginas mais leves
- Hoje só as capas têm cópias reduzidas; as páginas dos capítulos vão sempre no tamanho original.
- **API:** gerar cópias menores das páginas no envio e na importação, em segundo plano. O original é mantido. Um comando gera as das páginas antigas, em lotes e podendo ser retomado.
- **Leitor:** usar a cópia certa para a tela e a opção "Economizar dados". Com zoom, carrega o original. Os downloads também podem usar a versão menor.
- Medir antes e depois: tamanho por capítulo, nitidez do texto e espaço extra no armazenamento.

## Fase 2: Busca e catálogo
- Hoje "ceu" não encontra "Céu". A busca passa a ignorar acentos e a tolerar pequenos erros de digitação, no leitor e no painel.
- **Leitor:** no catálogo, excluir gêneros e filtrar por tags.

## Fase 3: Aplicativo Android
- Links do site abrem direto no aplicativo, se ele estiver instalado.
- Aviso de versão nova, com link para baixá-la no site, e, quando for indispensável, bloqueio de versões antigas demais. **Painel:** escolher a versão mínima.
- Baixar vários capítulos de uma vez, com fila que continua ao reabrir o aplicativo.

## Fase 4: Oferecer o aplicativo no site
- Gerar o aplicativo assinado e testá-lo no seu celular, atualizando por cima da versão anterior.
- **Leitor:** página "Aplicativo", com o botão de baixar, a versão, o tamanho, o código de conferência do arquivo (SHA-256) e o passo a passo para instalar fora da loja.
- Publicar o arquivo assinado junto com cada versão, sem a chave de assinatura no repositório.
- Sem domínio próprio ainda, a página "Aplicativo" fica pronta, mas **escondida** até você configurar o endereço do site e o arquivo.

## Fase 5: Release v0.8.0
- Documentação, changelog, teste de atualização a partir da 0.7.2, tag e imagens. Peço sua confirmação antes da tag.

## Decisões para você (sigo a recomendação se não comentar)
- **Distribuição (decidido):** primeiro no seu site. A Play Store fica para depois.
- **"Economizar dados" (decidido):** vem desligado, com a cópia adequada à tela sendo usada sempre.
- **Depende de você:**
  - **Chave de assinatura:** um arquivo com senha que prova que o aplicativo é seu. O Android só aceita uma atualização assinada com a mesma chave. Eu passo o comando para criá-la, uma única vez; você escolhe a senha e guarda cópias em lugar seguro. Se a perder, os leitores terão de desinstalar o aplicativo e instalar outro.
  - **Endereço público do site (para o futuro):** o domínio do leitor, da API e das imagens, que vai gravado no aplicativo. Ainda não existe, então os links e o download são feitos e testados neste computador e no seu celular; quando houver domínio, basta configurá-lo e gerar o aplicativo de novo.
  - **Cadastro de desenvolvedor na Google (para o futuro):** não é preciso nesta versão. Antes de distribuir aos leitores, conferimos se a Google já o exige para aplicativos fora da loja, o custo e o passo a passo.

## Como será feito
- Commits direto na `main`, só avançando com o CI verde. Migrações aditivas, compatíveis com a 0.7.2 e com os aplicativos já instalados. Em cada fase: permissões, E2E, acessibilidade, 320 px e os três temas.

**Fora desta versão:** distribuir o aplicativo aos leitores (espera o domínio próprio), cadastro de desenvolvedor na Google, publicar na Play Store, pré-renderizar as páginas para carregar mais rápido (muda a arquitetura), verificação de idade, outros idiomas e anúncios de rede no aplicativo.
