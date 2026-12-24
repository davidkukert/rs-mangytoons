# Plano da v0.9: moedas

**Objetivo:** o leitor compra moedas com Pix e libera capítulos, um a um, sem precisar assinar.

> **Situação:** aprovado em 2026-12-23 e lançado na 0.9.0. Falta testar o aplicativo assinado no celular e oferecê-lo no site. Recebimento em criptomoedas: a planejar na v0.10.

## Como funciona
- **Capítulo bloqueado:** hoje só o assinante lê. Passa a oferecer também "Liberar por N moedas".
- **Ficar grátis depois de um tempo (decidido):** é opcional, escolhido por obra. Com prazo, o capítulo fica grátis para todos no fim dele, como hoje. Sem prazo, continua bloqueado até você liberá-lo.
- **Assinante** lê tudo sem gastar moedas. **Capítulo liberado** fica com a pessoa para sempre.
- **Preço em moedas** definido por obra. Sem preço, a obra segue só para assinantes.

## Fase 1: Carteira e regras (API)
- Saldo calculado de um extrato em que nada é apagado: compra, uso, cortesia, devolução e correção.
- Dois toques ou dois aparelhos ao mesmo tempo não cobram duas vezes nem gastam mais do que há.
- As moedas de cortesia são gastas antes das compradas. Se o preço mudou com a tela aberta, a pessoa é avisada antes de gastar.
- O bloqueio passa a aceitar capítulos sem data para ficar grátis. As obras que já usam prazo não mudam.

## Fase 2: Comprar moedas
- Pacotes pagos com Pix, aproveitando os pedidos, a confirmação e o recibo das assinaturas.
- Desistência em até 7 dias devolve tudo se nenhuma moeda do pacote foi usada. Se alguma foi, a equipe decide.
- Pagamento contestado depois do uso: o saldo fica negativo, e a conta só libera capítulos quando ele for coberto.

## Fase 3: Leitor e aplicativo
- Página "Minhas moedas" com saldo, pacotes e extrato. Liberar um capítulo sempre pede confirmação e mostra quando ele fica grátis, ou que não há data.
- **Aplicativo:** usa o saldo, mas não vende nem diz onde comprar, como já é com a assinatura.

## Fase 4: Painel
- Pacotes, preço e prazo opcional por obra, vendas de moedas e capítulos mais liberados.
- Moedas de cortesia ou correção para uma conta, com motivo obrigatório e registro na auditoria.
- Capítulo apagado enquanto ainda estava bloqueado: as moedas voltam sozinhas.

## Fase 5: Direitos autorais (DMCA)
- Página pública "Direitos autorais", com link no rodapé e no aplicativo, e formulário que não exige conta: quem pede, contato, obra ou capítulos, prova de que é o titular ou o representa, e declaração de veracidade.
- **No painel:** fila de pedidos com prazo. A equipe tira a obra ou os capítulos do ar com um botão, responde por e-mail, e tudo fica na auditoria. O conteúdo removido não volta sem uma decisão registrada.
- Quem publicou pode contestar. Limite de envios e verificação do e-mail contra pedidos falsos.
- Se o conteúdo removido foi liberado com moedas, elas voltam para quem pagou.

## Fase 6: Release v0.9.0
- Termos, privacidade e exportação de dados com as moedas. Excluir a conta avisa que o saldo se perde.
- Changelog, atualização a partir da 0.8.1, teste no seu celular e na VPS. Peço sua confirmação antes da tag.

## Decisões para você (sigo a recomendação se não comentar)
- **Quais capítulos bloquear:** recomendo que valha para os novos, como hoje, com a opção de bloquear também capítulos já publicados, escolhidos um a um. Quem já tinha começado a ler um deles não perde o acesso.
- **Validade:** recomendo que as moedas não vençam.
- **Baixar para ler offline:** recomendo que continue só para assinantes, para a assinatura valer a pena.
- **Moedas de graça** (entrada diária, anúncios): recomendo deixar para depois.
- **Outras funções:** se você tiver mais alguma em mente, comente aqui. Se for grande, recomendo deixá-la para a v0.10.

## Para vender de verdade (depende de você)
- Conta do Mercado Pago com as chaves na VPS e seus dados de vendedor no painel. Até lá, desenvolvo e testo com pagamento simulado.
- Autorização para uso pago de cada obra, inclusive a que já está publicada. A página de DMCA atende a quem reclama, mas não substitui essa autorização: obra sem licença não deve ser vendida.
- Um e-mail para receber os pedidos de direitos autorais, por exemplo `dmca@mangytoons.app`.
- Um advogado conferir a página de DMCA e os termos, principalmente a devolução de moedas já usadas e as compras por menores de idade.

## Como será feito
- Commits direto na `main`, só avançando com o CI verde. Em cada fase: E2E, acessibilidade, 320 px e os três temas.

**Fora desta versão:** sorteios e caixas-surpresa, transferir moedas entre contas, trocá-las por dinheiro, cartão de crédito e venda dentro do aplicativo.
