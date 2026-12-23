# 0008 — Aplicativo Android a partir do leitor

## Contexto
O leitor já é uma SPA que funciona sem internet e recebe push. Queremos um
aplicativo para Android sem manter duas versões de cada tela.

## Decisão
- Capacitor, com os arquivos do leitor dentro do pacote, em vez de um endereço
  carregado da internet: abre sem conexão e é o que a loja espera.
- Um plugin próprio, pequeno, para o que a página não consegue fazer. As telas
  só perguntam `isApp()`.
- Push por Web Push (UnifiedPush com os serviços do Google), que a API já envia,
  em vez do Firebase: sem conta, chave nem código novo no servidor.
- O aplicativo não vende assinaturas.

## Consequências
- Mudanças nas telas só chegam ao aplicativo com uma versão nova dele. A API
  precisa continuar aceitando os aplicativos já instalados.
- Aparelhos sem os serviços do Google não recebem push.
- A API aceita a origem `https://localhost`.
