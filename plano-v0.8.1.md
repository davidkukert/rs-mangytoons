# Plano da v0.8.1: correções e melhorias

**Objetivo:** o leitor e o aplicativo se recuperarem sozinhos quando a internet ou o servidor falham. Sem migração nem configuração nova.

> **Situação:** aprovado em 2026-12-23; fases 1 a 3 prontas.

## Fase 1: Nada fica travado esperando
- **Problema:** nenhuma requisição do leitor nem do painel tem tempo limite. Se a conexão trava sem cair, como vi no seu celular, a tela carrega sem fim, a fila de downloads para e o progresso deixa de ser enviado.
- Tempo limite nas consultas, na renovação do login e nas páginas baixadas, com mensagem e "Tentar novamente".
- **Painel:** o envio de arquivos não é cortado enquanto estiver avançando.
- **Aplicativo:** o bloqueio de versões antigas deixa de esperar a resposta do site.

## Fase 2: Voltar sozinho
- **Problema:** com o servidor fora do ar e a internet ligada, só volta ao tocar em "Tentar novamente" ou reabrir.
- Ao voltar para a tela ou quando a conexão retorna, recarregar o que falhou e enviar o progresso e a fila.
- Um capítulo interrompido continua da página em que parou, em vez de recomeçar do zero.

## Fase 3: Varredura com internet ruim
- Percorrer as telas do leitor e do painel com a API lenta, travada, com erro e fora do ar.
- Corrigir o que ficar preso, sem mensagem ou perder o que a pessoa digitou. As falhas graves viram testes automáticos.

## Fase 4: Testes e dependências
- Investigar o teste das duas etapas, que falhou uma vez. Suspeita: o código de 30 segundos virou no meio do teste.
- Atualizações pequenas das dependências e um alerta de segurança numa ferramenta de desenvolvimento, que não vai para o site.

## Fase 5: Release v0.8.1
- Changelog, atualização a partir da 0.8.0, teste no seu celular e tag. Peço sua confirmação antes da tag.

## Decisões para você (sigo a recomendação se não comentar)
- **Tempo limite:** recomendo 20 segundos para consultas e 60 para cada página baixada. Vale para cada requisição, não para o total: as listas vêm em partes e cada página de capítulo é baixada separadamente, então um catálogo maior quase não muda o tempo de cada uma. Com 5 mil obras de teste, a busca mais pesada levou cerca de 0,3 segundo.
  - Na Fase 1, confirmo isso com um catálogo de teste de 5 mil obras e uma obra com mais de 1 mil capítulos, e ajusto os tempos se for preciso.
- **O que incomoda no uso (decidido):** nada por enquanto. A Fase 3 segue só com o que a varredura encontrar.

## Como será feito
- Commits direto na `main`, só avançando com o CI verde. Em cada fase: E2E, acessibilidade, 320 px e os três temas.

**Fora desta versão:** domínio e distribuição do aplicativo, funções novas e trocas grandes de ferramentas (TypeScript 7, ESLint 10).
