# Plano da v0.12: anúncios da A-ADS no site e no aplicativo

**Objetivo:** ganhar com anúncios de uma rede sem dar a ela acesso à conta de quem lê.

> **Situação:** código pronto na `main` em 2026-12-25, desligado. A 0.12.0 sai antes, com os anúncios desligados: faltam a tag, a VPS e o aplicativo assinado. Ligar só a partir de **12/03/2027**, quando o domínio completa os 3 meses que a A-ADS exige.

## O que mudou no plano
O plano começou com o Adsterra. Os termos dele proíbem o banner em iframe sem autorização escrita, e o código direto na página alcançaria a sessão de quem lê. Em 25/12/2026, a escolha passou para a A-ADS, que já entrega o banner em iframe.

- **Ficou mais simples:** não precisa de subdomínio, DNS nem configuração no servidor. O quadro mostra uma página da própria A-ADS.
- **Não mudou:** só banners; início, catálogo, obra e fim do capítulo; aceite com 18 anos ou mais; nada para assinantes; liga e desliga separado no site e no aplicativo.

## Pronto
- Painel e API: o código do bloco, o que aparece em cada lugar e o tamanho no celular.
- Site e aplicativo: o quadro isolado. O toque no anúncio abre outra aba ou o navegador.
- Privacidade, termos e o guia [`docs/operations/ads.md`](docs/operations/ads.md).

## Em março
1. Reler as regras da A-ADS e perguntar ao suporte sobre a verificação (o robô precisa ver o banner, que só aparece depois do aceite) e sobre o aplicativo.
2. Criar o bloco, bloqueando apostas, conteúdo adulto, bebidas e cigarro.
3. Ligar no site, conferir, e só depois no aplicativo.

## Falta para lançar a versão
- Tag, imagens, VPS e aplicativo assinado. Decidido em 2026-12-28: sai antes de março, com os anúncios desligados.

## Riscos
- **Direitos autorais:** quem publica responde pelo conteúdo. Uma denúncia válida pode suspender os ganhos.
- **Ganho baixo:** eles contam uma visualização por IP por dia.
- **Verificação:** se o robô não conseguir ver o banner, será preciso um ajuste no site.
