# Plano da v0.10: pagamento em criptomoedas

**Objetivo:** o leitor paga moedas e assinaturas em criptomoeda, e o dinheiro cai direto na sua carteira.

> **Situação:** aprovado em 2026-12-24. Fase 1 concluída com **parada**: o Bitcart sem o plugin não é seguro para USDT e USDC. Aguardando a escolha da alternativa.

## Decidido
- Só criptomoeda por enquanto. O código do Pix continua no projeto, desligado.
- Bitcart na própria VPS, sem o plugin pago. Quem paga com USDT ou USDC usa uma carteira própria, não uma corretora.
- Só são vendidas obras com autorização.

## Como funciona para o leitor
- Escolhe o pacote ou o plano, com preço em reais, e a moeda para pagar. Com USDT ou USDC, informa o endereço da carteira de onde vai pagar.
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

## Fase 2: Integração na API
- Bitcart como mais um provedor, com os mesmos pedidos e recibos. Cada pagamento é conferido no Bitcart e libera uma vez só, depois das confirmações da rede.
- Em USDT e USDC, a API só mostra o endereço se ele for o da sua carteira, gravado na configuração.
- Pagamento a menos, a mais ou atrasado vai para uma fila no painel.

## Fase 3: Tela de pagamento no leitor
- Página própria, em português e nos três temas. O Bitcart não fica exposto na internet.
- Avisos sobre a rede certa e corretoras. Pix e Mercado Pago saem das telas, dos termos e da privacidade.
- Trocar no rodapé a frase "Todo o conteúdo publicado é próprio, licenciado ou autorizado pelos autores" por um slogan simples: **"Sua próxima história começa aqui."** O link "Direitos autorais" continua lá.

## Fase 4: Painel e devoluções
- **Devolução manual:** a VPS não tem a chave da sua carteira. O leitor informa onde quer receber, você transfere e registra o código da transação. O valor é o pago em reais, convertido na cotação do dia.
- Vendas com moeda, rede, valor, cotação e transação, e exportação para o contador.
- **Autorização por obra:** marcação "tenho autorização para vender", desligada por padrão e registrada na auditoria. Sem ela, não dá para bloquear capítulos nem cobrar.

## Fase 5: VPS e release v0.10.0
- Bitcart em rede interna, com versão fixa, limite de memória, backup e alerta por e-mail se parar. Nesse caso, só as compras ficam indisponíveis.
- Um pagamento real pequeno, feito por você, antes de abrir as vendas. Peço sua confirmação antes de mexer na VPS e antes da tag.

## Decisões para você (sigo a recomendação se não comentar)
- **Moedas aceitas:** recomendo USDT e USDC na Polygon como opção principal, pela taxa baixa. Bitcoin fica como segunda opção, para quem só tem conta em corretora.
- **Pagamento a menos:** recomendo tolerar até 1% de diferença. Acima disso, você decide no painel.
- **Rede de taxa baixa:** na Polygon, enviar USDT ou USDC custa hoje menos de R$ 0,01 (estimativa de 24/12/2026), então pacotes baratos funcionam. No Bitcoin custa cerca de R$ 1 e varia muito, então ele só aparece em compras a partir de R$ 20. A Tron fica de fora: cerca de R$ 10 por envio.

## Depende de você
- Uma carteira própria. **Nunca me mande as palavras de recuperação nem a chave privada.** Só preciso do endereço público e, para Bitcoin, da chave pública estendida.
- Contador para impostos e registro das vendas. Advogado para os termos e a devolução.

## Como será feito
- Commits direto na `main`, só avançando com o CI verde. Em cada fase: testes da API, E2E, acessibilidade, 320 px e os três temas.

**Fora desta versão:** Pix, USDT ou USDC vindo de corretora, conversão automática para reais, devolução automática, Lightning e venda dentro do aplicativo.
