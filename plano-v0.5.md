# Plano da v0.5: comunidade, leitura em qualquer lugar e assinatura

**Objetivo:** deixar os leitores montarem e compartilharem listas e se encontrarem, levar a leitura para o celular e para fora da internet, e abrir uma forma de receita. É bem maior que a v0.4: são 11 fases, com versões de teste no caminho.

> **Situação:** aprovado em 2026-12-22. Todas as fases concluídas em 2026-12-22. O aplicativo Android ainda não foi testado num celular de verdade.

**Nomes:** "coleções" continuam sendo as da equipe (Vitrine); "listas" são as dos leitores. As duas aparecem na mesma página.

## Fase 1: Minhas listas
- **Leitor:** botão "Adicionar a uma lista" na página da obra; criar lista com nome e descrição, ordenar e remover obras, excluir a lista.
- **Leitor:** nova aba "Listas" na Biblioteca. Toda lista nasce **privada**: só quem criou vê.
- Limites: 50 listas por conta e 200 obras por lista.

## Fase 2: Listas públicas com moderação
- **Leitor:** tornar uma lista pública ou privada quando quiser. A pública tem página própria com link para compartilhar e mostra o nome de exibição de quem criou.
- **Palavras proibidas:** se o nome ou a descrição tiver uma, a lista **não é publicada** até alguém da moderação aprovar. Vale também ao editar uma lista já pública: ela sai do ar até a aprovação. Quem criou continua vendo a lista, com o aviso "Em análise", e recebe a resposta no sino.
- **Leitor:** denunciar a lista de outra pessoa. A denunciada continua no ar até a decisão.
- **Painel:** nova aba "Listas" em "Relatos", com as que esperam aprovação (palavra destacada) e as denunciadas. Dá para aprovar, recusar, ocultar e restaurar, tudo na auditoria. Usa a permissão `comments.moderate`, e quem está suspenso de comentar também não publica listas.
- **Painel:** ligar e desligar as listas públicas no site todo.

## Fase 3: Página "Coleções"
- **Leitor:** nova página `/colecoes`, com link no menu: coleções da equipe no topo e listas públicas abaixo, por mais recentes ou mais curtidas, com busca pelo nome.
- **Leitor:** curtir listas de outras pessoas; as curtidas ficam na aba "Listas" da Biblioteca.
- **Leitor:** bloco "Aparece em" na página da obra, com coleções e listas públicas.
- **Painel:** na Vitrine, copiar uma lista pública para uma coleção da equipe, com crédito a quem criou.

## Fase 4: Ajustes da v0.4
- **Moderador:** desligar e religar os comentários de uma obra direto da fila de comentários, sem precisar de acesso à página das obras.
- **Comentários:** aviso no sino quando alguém responder ao seu comentário, com opção de desligar.

## Fase 5: Perfil público e seguir pessoas
- **Leitor:** página pública com nome de exibição, texto curto e listas públicas. Vem **desligada**; cada pessoa liga e escolhe o que mostrar. E-mail e histórico nunca aparecem.
- **Leitor:** seguir pessoas, com aviso no sino quando publicarem uma lista, e bloquear quem incomoda.
- **Painel:** denúncias de perfil na mesma fila; o texto segue a regra das palavras proibidas das listas.

## Fase 6: Listas em grupo e comentários em listas
- **Leitor:** convidar pessoas para editar uma lista, por link que expira ou pode ser cancelado. Quem criou pode remover participantes; edições simultâneas não se perdem.
- **Leitor:** comentários nas listas públicas, com as regras e a moderação dos capítulos. Quem criou pode desligá-los na sua lista.

## Fase 7: E-mail e push
- **Leitor:** escolher, por tipo de aviso (capítulo novo, resposta, seguidos), entre sino, push e e-mail. Push e e-mail vêm desligados; o e-mail é um resumo diário, com link para sair.
- **Painel:** acompanhar envios e falhas. Exige configurar o servidor de e-mail e as chaves de push.

## Fase 8: Pagamentos
- **Decidido em 2026-12-22:** sem CNPJ e só com Pix, a assinatura é um acesso por período, pago pelo Mercado Pago. O débito automático (Pix Automático) exige CNPJ; por isso, com a renovação ligada, o sistema prepara o próximo Pix e avisa, e o leitor confirma o pagamento.
- **Leitor:** comprar dias de acesso, ver a situação, ligar a renovação e desistir. O pagamento acontece na página do provedor.
- **Painel:** definir o que é de assinante, ver assinaturas e dar acesso de cortesia. Nova permissão `billing.manage`, com auditoria.
- **Termos e privacidade:** reviso os textos e o fluxo de assinatura com base nas leis brasileiras, consultando os textos oficiais:
  - Código de Defesa do Consumidor e decreto do comércio eletrônico: preço e renovação claros, cancelamento fácil e devolução em até 7 dias.
  - LGPD: que dados guardamos e por quê, além de baixar e excluir os próprios dados.
  - Marco Civil da Internet e regras de proteção a crianças e adolescentes: remoção de conteúdo, registros de acesso, idade e classificação das obras.
- Entrego também uma lista do que faltar, como CNPJ, endereço e contato, que só você pode informar. Minha revisão reduz os riscos, mas **não garante a legalidade**: um advogado precisa aprovar os textos antes da primeira cobrança real, e um contador, os impostos.
- Desenvolvida e testada em modo de teste. Cobrar de verdade depende dessa aprovação e da sua conta no provedor.

## Fase 9: Leitura offline
- **Só para assinantes:** baixar capítulos, ver o espaço usado e apagar; o progresso sincroniza quando a internet volta.
- Os downloads expiram em 30 dias e somem ao sair da conta ou quando a assinatura termina. **Painel:** proibir downloads por obra.

## Fase 10: Aplicativo para Android
- Feito a partir do leitor atual (Capacitor), com push e leitura offline, sem reescrever tudo.
- A primeira versão **não vende assinatura dentro do app**, por causa das regras da loja; quem já assina tem acesso normal.
- Eu gero o aplicativo aqui para você instalar e testar. Publicar na Play Store exige a sua conta de desenvolvedor na Google.

## Fase 11: Release v0.5.0
- Termos de uso e privacidade, changelog, documentação, checklist, tag e imagens (peço sua confirmação antes da tag).

## Como será feito
- Commits direto na `main`, só avançando com o CI verde. Migrações apenas aditivas, compatíveis com a 0.4.0.
- Em cada fase: testes de permissão, privacidade e concorrência no PostgreSQL, E2E, acessibilidade, telas de 320 px e os três temas.
- Ordem: 1, 2, 3, 5 e 6 em sequência; 4, 7 e 8 podem trocar de lugar; a 9 depende da 8, e a 10 depende da 7 e da 9.
- Versões de teste (`v0.5.0-rc`) depois das fases 4, 6 e 9, para você experimentar aos poucos. Peço confirmação antes de cada uma.

## Decisões tomadas
- **Publicação (decidido):** na hora; com palavra proibida no nome ou na descrição, só depois de aprovada pela moderação.
- **Listas públicas no lançamento (decidido):** ligadas.

- **Escopo (decidido):** entram também grupo, seguir, perfil, comentários em listas, e-mail, push, offline, pagamentos e aplicativo.
- **O que vender (decidido):** assinatura mensal com capítulos antecipados e download para ler offline; os capítulos ficam grátis para todos depois de alguns dias. As obras precisam ter autorização para uso pago.
- **Provedor de pagamento (decidido):** Mercado Pago, somente Pix.
- **Aplicativo (decidido):** somente Android.

**Fora desta versão:** aplicativo para iOS.
