# Redes de anúncios

O site aceita uma rede por vez; o aplicativo, só a A-ADS. As duas vêm desligadas.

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

# A-ADS

Só banners, no site e no aplicativo. Ainda não foi ligada de verdade: os testes usam um banner simulado.
Escolhida em 25/12/2026 no lugar da Adsterra, que proíbe iframe sem autorização escrita. O domínio
`mangytoons.app` é de 12/12/2026, e eles exigem 3 meses: **só dá para cadastrar a partir de 12/03/2027**.

## Como funciona

- O banner é uma página deles num quadro com `sandbox`: não lê a sessão, não muda a página, não baixa
  arquivos e só abre outra janela com um toque. No aplicativo, o toque abre o navegador, e celulares com um
  WebView antigo, sem esse isolamento, não mostram os banners.
- Um bloco serve para o site todo. O tamanho é escolhido no painel (celular) e pela tela (728x90 nas largas).
- Aparece só para quem aceita dizendo ter 18 anos ou mais. O site não guarda a idade de ninguém: vale o que a
  pessoa diz. Nunca aparece para assinantes, nem em obras que não sejam livres.
- Eles contam uma visualização por IP por dia em toda a rede. Mais lugares não rendem mais, e eles
  recomendam no máximo dois por página.

## Antes de ligar

1. **Releia as regras:** [requisitos](https://help.aads.com/en/article/how-to-create-an-ad-unit-1pqx5hd/) e
   [termos](https://aads.com/terms-of-service/). Podem ter mudado.
2. **Pergunte ao suporte** (support@aads.com):
   - **A verificação.** O robô deles precisa ver o banner na página cadastrada, e aqui ele só aparece depois do
     aceite. Sem a verificação, nada é contado. Pergunte como fazer nesse caso. Se for preciso, dá para criar uma
     página só para o robô.
   - **O aplicativo.** Se o mesmo bloco pode ser usado num APK de fora da Play Store.
   - **Os IPs do robô**, para liberar no Cloudflare se ele bloquear.
3. **Direitos autorais.** Quem publica responde pelo conteúdo, e uma denúncia válida pode suspender os ganhos.
4. **Textos.** Se a página "Privacidade" foi editada no painel, copie a parte "Anúncios da A-ADS".

## Passo a passo

1. **Bloco:** na A-ADS, crie um bloco para o endereço do leitor, para computador e celular, e marque para **não**
   mostrar apostas, conteúdo adulto, bebidas e cigarro. O site promete não aceitar esses anúncios.
2. **Painel:** em "Anúncios", "A-ADS", cole o código do bloco e ligue primeiro só no site.
3. **Verificação:** na A-ADS, peça para verificar o código.
4. **Aplicativo:** ligue só depois da resposta do suporte. Vale nas versões 0.12.0 ou mais novas.
5. **Confira** numa janela anônima. Não clique nos próprios anúncios.

Para desligar, desmarque no painel: vale na próxima página aberta.
