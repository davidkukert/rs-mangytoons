# Redes de anúncios

O site aceita uma rede por vez; o aplicativo, só a Adsterra. As duas vêm desligadas.

# Google AdSense

Opcional e desligada. Sem ela, o site mostra só os anúncios próprios. O AdSense real ainda
não foi testado: os testes usam uma rede simulada, porque o Google só entrega anúncios
em sites aprovados.

## O que muda no site

- Entra no início, no catálogo e nas páginas de obras de classificação livre, só para quem
  aceitou. Quem recusa, assinantes e o aplicativo nunca carregam nada do Google.
- Os pedidos são sempre de anúncios não personalizados
  (`requestNonPersonalizedAds` e `data-tag-for-age-treatment="2"`), porque menores usam o
  site. Mesmo assim, o Google recebe o IP e usa cookies para limitar repetições.
- **Risco:** código de terceiros passa a rodar nessas páginas, e lá alcança o que o site
  guarda no navegador, inclusive a sessão de quem entrou. Login, conta, pagamento e
  leitura continuam fechados. Se isso não for aceitável, use só anúncios próprios.

## Passo a passo

1. **Conta:** crie a conta em <https://adsense.google.com> e adicione o endereço do leitor.
2. **Termos:** peça ao advogado para aprovar a parte "Anúncios" dos termos e publique um
   aviso (painel, Vitrine, "Avisos") antes de ligar.
3. **Servidor:** no `.env` do deploy, `ADSENSE_CLIENT=ca-pub-…` (o código da conta), e suba o
   leitor de novo. Isso libera o código do Google e publica `https://<leitor>/ads.txt`.
   Confira o `ads.txt` no navegador.
4. **Aprovação:** peça a revisão do site no AdSense, usando o `ads.txt` para comprovar que
   ele é seu. Pode levar semanas.
5. **Categorias:** no AdSense, em "Segurança da marca", "Conteúdo", "Controles de bloqueio",
   "Gerenciar categorias sensíveis", confira que **jogos de azar e apostas** e **bebidas
   alcoólicas** estão bloqueados (vêm assim) e bloqueie as demais que o site não aceita, como
   **referências a sexo** e **namoro**. Os nomes podem mudar. O bloqueio é do Google, e algum
   anúncio pode escapar: a conta também permite bloquear um anúncio ou anunciante.
6. **Anúncios automáticos:** deixe **desligados** na conta. Eles colocariam anúncios em
   lugares que o site não escolheu, inclusive em janelas por cima da página.
7. **Blocos:** crie um bloco de display para cada lugar (início, catálogo, obra) e copie o
   número de `data-ad-slot`.
8. **Painel:** em "Anúncios", "Rede do Google", informe o código da conta e, em cada lugar,
   o que aparece e o número do bloco. Ligue a rede e confira que os anúncios do site também
   estão ligados.
9. **Confira** em uma janela anônima: o pedido de aceite aparece, "Recusar" não carrega nada
   de `googlesyndication.com`, e "Aceitar" mostra o anúncio. Não clique nos próprios
   anúncios: o Google pode suspender a conta.

## Desligar

No painel, desmarque "Usar a rede do Google": vale na próxima página aberta. Para fechar
também a CSP, esvazie `ADSENSE_CLIENT` e suba o leitor de novo.

## Problemas comuns

| Sintoma | Verificar |
|---|---|
| O pedido de aceite não aparece | rede e anúncios ligados no painel; `ADSENSE_CLIENT`; se já escolheu, está no rodapé, "Preferências de anúncios"; assinantes não veem. Quem abriu o site pelo login só vê ao recarregar |
| Aceitou e o espaço fica vazio | site ainda não aprovado, bloco novo (até uma hora) ou nenhum anúncio disponível; bloqueador de anúncios |
| Aviso de `ads.txt` no AdSense | `https://<leitor>/ads.txt` precisa mostrar uma linha com `pub-…` |

# Adsterra

Só banners, no site e no aplicativo. A Adsterra real ainda não foi testada: os testes usam uma
rede simulada.

## Como funciona

- O código dela roda numa página que só tem o banner (`deploy/web/ads.html`), num endereço próprio
  (`ADS_DOMAIN`). O leitor a mostra num quadro com `sandbox`: ela não lê a sessão, não muda a página,
  não baixa arquivos e só abre outra janela com um toque. No aplicativo, o toque abre o navegador, e
  celulares com um WebView antigo, sem esse isolamento, não mostram os banners.
- **`ADS_DOMAIN` nunca pode ser o endereço do leitor, do painel ou da API**: isso acabaria com o
  isolamento.
- Popunder, Social Bar e Interstitial não são aceitos: rodam na página inteira.
- Aparece só para quem aceita dizendo ter 18 anos ou mais. O site não guarda a idade de ninguém: vale o
  que a pessoa diz. Nunca aparece para assinantes, nem em obras que não sejam livres.

## Antes de ligar

1. **Autorização por escrito.** Os termos da Adsterra proíbem o banner em iframe sem ela. Peça também para
   o aplicativo, distribuído fora da Play Store.
2. **Categorias.** Peça o bloqueio de apostas, conteúdo adulto, namoro, bebidas e cigarro. Sem isso, não ligue:
   o site promete não aceitar esses anúncios.
3. **Direitos autorais.** Eles recusam sites que violem direitos de terceiros, e quem publica responde pelos
   prejuízos.
4. **Textos.** Se a página "Privacidade" foi editada no painel, copie a parte "Anúncios da Adsterra".

## Passo a passo

1. **DNS:** crie `ADS_DOMAIN` (por exemplo, `anuncios.seu-site`), apontando para o servidor.
2. **Banners:** na Adsterra, crie um banner 320x50 ou 300x250 para cada lugar e, se quiser, um 728x90 para
   telas largas.
3. **Servidor:** no `.env` do deploy, preencha `ADS_DOMAIN` e `ADSTERRA_ORIGIN`, o endereço que aparece no
   código do banner antes de `/…/invoke.js`, com `https://`. Suba o leitor e o proxy. Se a Adsterra trocar esse
   endereço, troque aqui.
4. **Painel:** em "Anúncios", "Adsterra", cole o código de cada banner e ligue primeiro só no site.
5. **Aplicativo:** assine uma versão nova depois do passo 3 (ela pergunta o endereço ao site) e só então
   ligue nele.
6. **Confira** numa janela anônima. Não clique nos próprios anúncios.

Para desligar, desmarque no painel: vale na próxima página aberta.
