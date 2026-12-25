# Plano da v0.12: anúncios do Adsterra no site e no aplicativo

**Objetivo:** ganhar com anúncios do Adsterra sem dar a eles acesso à conta de quem lê.

> **Situação:** Fases 1 a 4 e os textos prontos na `main` em 2026-12-25, desligados. Falta a resposta do Adsterra (Fase 0) para lançar e testar com a rede real.

## Como é hoje
- Há anúncios próprios (site e aplicativo) e uma integração com o Google AdSense, desligada e só no site.
- O pedido de aceite, os lugares (início, catálogo, obra) e o "sem anúncios para assinantes" já existem e serão aproveitados.
- A privacidade promete: nada de apostas, bebidas, cigarro ou conteúdo adulto, e nenhuma rede no aplicativo.

## Fase 0: conta e autorização (você)
- Criar a conta, cadastrar o leitor e ver se o site é aprovado.
- Pedir por escrito ao Adsterra: usar o banner dentro de um iframe, usar no aplicativo (APK fora da Play Store) e bloquear categorias. **Os termos proíbem o iframe sem autorização escrita (item 4.7).**
- Enquanto isso, dá para testar um Smartlink como anúncio próprio, sem código novo, se o Adsterra aceitar esse uso.

## Fase 1: página isolada de anúncios
- Endereço próprio, `anuncios.mangytoons.app`, que só contém o banner. O leitor a mostra num quadro isolado, sem alcançar sessão, conta ou recursos do aparelho.
- Só banners: 320x50 e 300x250 no celular, 728x90 no computador. O espaço é reservado, para a página não pular.

## Fase 2: painel e API
- Em "Anúncios", escolher a rede (nenhuma, Google ou Adsterra) e informar o código de cada lugar e tamanho.
- Ligar e desligar separadamente no site e no aplicativo.

## Fase 3: site
- Início, catálogo, obra e, se você quiser, fim do capítulo. Nunca entre as páginas da leitura, no login, na conta ou nas doações.
- Só depois do aceite. Não aparece para assinantes nem em obras que não sejam livres. **Ajuste:** o site não guarda idade nem data de nascimento, então não dá para reconhecer contas de menores; a proteção é o aceite com a confirmação de 18 anos.

## Fase 4: aplicativo
- O mesmo quadro isolado, com o mesmo aceite. O toque no anúncio abre no navegador.
- Exige uma versão nova assinada. As versões antigas continuam só com os anúncios próprios.

## Fase 5: textos e release
- Atualizar privacidade e termos: Adsterra, cookies, aplicativo e a promessa sobre categorias.
- Testes de sempre (API, E2E, acessibilidade, 320 px, três temas), volta para a 0.11 e teste no seu celular.

## Decisões para você (sigo a recomendação se não comentar)
- **Formatos:** só banners. Popunder e Social Bar rodam na página inteira, abrem janelas e alcançam a sessão.
- **Idade:** o aceite pede para confirmar 18 anos ou mais. Não encontrei opção de anúncio sem personalização no Adsterra.
- **Fim do capítulo:** incluir. É o lugar mais visto, e o quadro isolado torna isso seguro.
- **Se o Adsterra negar o iframe:** não colocar o código direto na página; ficar no Smartlink ou procurar outra rede.

## Riscos
- **Direitos autorais:** os termos proíbem sites que violem direitos de terceiros, e quem publica responde pelos prejuízos do Adsterra. Obras sem autorização podem levar à recusa ou ao bloqueio da conta e do saldo.
- **Tipo de anúncio:** não achei na documentação como bloquear apostas e conteúdo adulto. Sem esse bloqueio, não recomendo ligar.

**Fora desta versão:** popunder, Social Bar, recompensa por ver anúncio (proibida pelos termos) e relatório de ganhos no painel.
