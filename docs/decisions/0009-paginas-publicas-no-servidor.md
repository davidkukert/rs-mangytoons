# 0009 — Páginas públicas desenhadas no servidor

## Contexto
No leitor como SPA (ADR 0005), a capa só é pedida depois de baixar e executar o app e de a
consulta voltar. Com 4G lento, a parte principal da tela aparecia em cerca de 5 s.

## Decisão
- Início, catálogo sem filtros e páginas de obras saem prontas de um servidor Node (serviço
  `pages`), sempre como as vê quem não entrou na conta. As outras páginas continuam SPA.
- O nginx do leitor guarda cada página por 30 s e nunca entrega uma mais velha.
- Quem tem conta recebe a SPA. O navegador avisa com o cookie `mt_in=1`, que não identifica
  ninguém e não vale como credencial: a sessão continua no `localStorage`.
- Obras adultas não são desenhadas, para a capa e a sinopse não ficarem no HTML.
- Se o serviço falhar, demorar mais de 3 s ou for de outro build, vai a SPA.
- O serviço usa a mesma imagem do leitor e é opcional (`PAGES_URL`). O aplicativo Android
  continua com a SPA embutida.

## Consequências
- O ganho é só na primeira página aberta por quem não entrou.
- Mais um processo no servidor, limitado a 384 MB no Compose.
- Um capítulo agendado, ou uma obra retirada, leva até 30 s a mais para mudar nessas páginas.
- O código dessas páginas roda também no servidor: `window`, `localStorage` e variáveis de
  módulo com dados de uma visita não podem ser usados ali. O estado que é só do navegador
  entra em `plugins/00-of-this-browser.client.ts`.
- Descartadas: gerar páginas estáticas, porque as URLs das capas expiram, e mandar só os dados
  e a capa no HTML, que não melhorou a página da obra.
