# Plano da v0.10: pagamento em criptomoedas

**Objetivo:** o leitor paga moedas e assinaturas em criptomoeda, e o dinheiro cai direto na sua carteira.

> **Situação:** pagamento em criptomoedas **cancelado** em 2026-12-24, por dar trabalho demais. O código da API foi retirado; está no histórico, no commit `3a5132f`. As vendas continuam desligadas. O texto abaixo fica como registro.

## Decidido
- Só criptomoeda por enquanto. O código do Pix continua no projeto, desligado.
- **Proposta:** USDC e USDT na rede Solana, com o padrão Solana Pay, conferidos pela nossa API. O Bitcart foi descartado. Quem paga usa uma carteira própria, não uma corretora.
- Só são vendidas obras com autorização.

## Como funciona para o leitor
- Escolhe o pacote ou o plano, com preço em reais, e paga com USDC ou USDT. No celular, um botão abre a carteira já preenchida; no computador, um QR code.
- Vê o valor exato, o endereço, o QR code, a rede e o tempo restante. A cotação vale por 30 minutos.
- O site confirma sozinho e libera, mesmo com a página fechada. O aplicativo continua sem vender: só usa o saldo.

## Fase 1: Teste do Bitcart no seu computador
- Medir memória e disco. Conferir preço em reais, confirmação e pagamento a menos, a mais e atrasado, em redes de teste.
- Testar se alguém consegue ficar com o pagamento de outra pessoa informando o endereço dela.
- **Ponto de parada:** se algo disso falhar, paro e mostro as alternativas.

### Resultado (2026-12-24, Bitcart 0.11.2.0, cópia local da rede Polygon)
- **Falhou, golpe do endereço:** dois pedidos informaram a mesma carteira. A dona dela pagou, e o Bitcart liberou o pedido de quem informou o endereço por último. Os endereços de quem já pagou são públicos na rede.
- **Falhou, pagamento atrasado:** o pedido fica como expirado, com valor recebido zero.
- Passou: preço em reais, pagamento certo (confirmado em 4 s na rede simulada), a menos (`paid_partial`) e a mais (`paid_over`).
- Memória: cerca de 760 MB com Polygon e Bitcoin. Pagamentos em Bitcoin não foram testados.

### Segunda alternativa: Solana Pay (2026-12-24, rede Solana local)
- O código do pedido vai dentro do pagamento. Identificou certo os pagamentos exato, a menos, a mais e em duas partes.
- **Golpes barrados:** pedido aberto sem pagar, moeda falsa, valor mínimo com o código de outra pessoa e um pagamento só para dois pedidos.
- Pago à mão, sem o código: aparece na conta da loja, sem pedido.
- Na Fase 2: o leitor da API leu pagamentos reais da rede em dois servidores públicos, com os mesmos valores.
- **Falhou, QR code na Phantom (Android, rede de testes, moeda de teste):** o leitor fica em "Enviar" e usou o endereço e o número do valor, mas com SOL como moeda, e o código do pedido não foi junto. Um pedido de R$ 10 em USDC viraria 1,77 SOL, cerca de R$ 590. Não mostrar QR code de pagamento. Alternativa a testar: o site monta a transação e a carteira só aprova.
- Taxa em transferências reais recentes: menos de R$ 0,01 (só quatro amostras).
- Falta testar: uma carteira de verdade no celular. Pagamento atrasado e valor único passaram na Fase 2, com a rede simulada.

## Fase 2: Integração na API
- Solana Pay como mais um provedor, com os mesmos pedidos e recibos. A API procura na rede o código do pedido e confere moeda, conta de destino e valor. Cada pagamento libera uma vez só, depois de definitivo na rede.
- Cada pedido também tem um valor único, como reserva para quem paga à mão. Mais de um servidor da rede configurado, para não depender de um só.
- O endereço da sua carteira fica na configuração do servidor. Nenhuma chave privada fica na VPS.
- Pagamento a menos, a mais ou atrasado vai para uma fila no painel.

## Fase 3: Tela de pagamento no leitor
- Antes da tela, um teste com uma carteira de verdade no seu celular.
- Página própria, em português e nos três temas.
- Avisos sobre a rede certa e corretoras. Pix e Mercado Pago saem das telas, dos termos e da privacidade.
- Trocar no rodapé a frase "Todo o conteúdo publicado é próprio, licenciado ou autorizado pelos autores" por um slogan simples: **"Sua próxima história começa aqui."** O link "Direitos autorais" continua lá.

## Fase 4: Painel e devoluções
- **Devolução manual:** a VPS não tem a chave da sua carteira. O leitor informa onde quer receber, você transfere e registra o código da transação. O valor é o pago em reais, convertido na cotação do dia.
- Vendas com moeda, rede, valor, cotação e transação, e exportação para o contador.
- **Autorização por obra:** marcação "tenho autorização para vender", desligada por padrão e registrada na auditoria. Sem ela, não dá para bloquear capítulos nem cobrar.

## Fase 5: VPS e release v0.10.0
- Alerta por e-mail se a API perder contato com a rede Solana. Nesse caso, só as compras ficam indisponíveis.
- Um pagamento real pequeno, feito por você, antes de abrir as vendas. Peço sua confirmação antes de mexer na VPS e antes da tag.

## Decisões para você (sigo a recomendação se não comentar)
- **Moedas aceitas:** recomendo USDC e USDT na Solana. Bitcoin fica fora desta versão.
- **Pagamento a menos:** recomendo tolerar até 1% de diferença. Acima disso, você decide no painel.
- **Rede de taxa baixa:** na Solana, as transferências que medi em 24/12/2026 custaram menos de R$ 0,01, então pacotes baratos funcionam.

## Depende de você
- Uma carteira própria. **Nunca me mande as palavras de recuperação nem a chave privada.** Só preciso do endereço público da Solana.
- Contador para impostos e registro das vendas. Advogado para os termos e a devolução.

## Como será feito
- Commits direto na `main`, só avançando com o CI verde. Em cada fase: testes da API, E2E, acessibilidade, 320 px e os três temas.

**Fora desta versão:** Pix, Bitcoin, outras redes, USDT ou USDC vindo de corretora, conversão automática para reais, devolução automática, Lightning e venda dentro do aplicativo.
