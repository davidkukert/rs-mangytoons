# Leitor (apps/reader-web)

SPA Nuxt que conversa **somente** com a API GraphQL. Não acessa banco
nem storage diretamente: as imagens chegam como URLs assinadas e temporárias emitidas
pela API.

## Rotas

| Rota | Conteúdo |
|------|----------|
| `/` | continuar lendo, novos capítulos com link para o calendário, "Para você" com o motivo de cada sugestão (com login), populares |
| `/catalogo` | busca e filtros (tipo, situação, gêneros, gêneros a deixar de fora em `sem`, tags, ordenação) sincronizados com a URL |
| `/calendario` | capítulos agendados dos próximos 7 dias, por dia e no fuso do aparelho, das obras que divulgam a data |
| `/colecoes` | coleções da equipe e listas públicas dos leitores, com busca (`q`) e ordem (`ordem=curtidas`) |
| `/colecoes/:slug` | coleção escolhida pela equipe |
| `/obras/:slug` | detalhes, biblioteca/favorito, nota do leitor (`RatingControl`), próximo capítulo agendado, se a obra divulga, e lista de capítulos com estado de leitura |
| `/ler/:capitulo` | visualizador (`?pagina=N` abre numa página) |
| `/biblioteca` | abas biblioteca (por status), favoritos, listas e histórico — exige login |
| `/listas/:id` | lista feita pelo leitor: obras em ordem, organizar (cada mudança é salva na hora), editar, excluir e tornar pública; as públicas abrem para todos, com link para compartilhar e denúncia |
| `/convite#código` | aceita o convite para editar uma lista; o código vem depois de `#` para não aparecer nos registros do servidor |
| `/grupos` | grupos de tradução, com busca e "Só os que sigo". O link no rodapé aparece quando há grupos ou quando o pedido está ligado (`siteParts.groups`, `groupRequests`) |
| `/grupos/:slug` | página do grupo: obras, lançamentos, equipe, links (com o aviso de sites externos), seguir e denunciar |
| `/grupos/pedir` | pedido de cadastro de um grupo; só quando ligado no painel |
| `/pessoas/:id` | perfil público: texto, listas, seguir, bloquear e denunciar. A pessoa liga e escolhe o que mostrar em `/perfil` |
| `/notificacoes` | capítulos novos das obras em "Lendo" ou favoritas, por dia e obra, respostas a comentários e decisões sobre listas — exige login. A resposta abre `/ler/:id?comentario=`, já na conversa. O sino do cabeçalho (`NotificationBell`) mostra os recentes e atualiza a contagem ao abrir, ao voltar para a aba e a cada 2 min com ela visível |
| `/perfil` | estatísticas, nome, senha, verificação em duas etapas (`UiTwoFactor`), sugestões (liga e desliga "Para você"), notificações (`NoticeSettings`: sino, push e e-mail por assunto), sessões e "Seus dados" (baixar a cópia, excluir a conta) — exige login |
| `/aplicativo` | o aplicativo Android para baixar, quando o site o oferece ([android.md](android.md)) |
| `/downloads` | fila e capítulos baixados neste navegador, espaço usado e apagar; funciona sem internet — exige login |
| `/assinatura` | planos, compra com Pix, renovação, compras e desistência. O provedor devolve para `?pedido=`, que confere o pagamento por cerca de 80 s |
| `/emails#confirmar=…`, `/emails#sair=…` | links dos e-mails: confirmar o endereço ou parar o resumo, sem login |
| `/entrar`, `/cadastro`, `/recuperar-senha`, `/redefinir-senha` (alias `/reset-password`) | conta |

## Organização

- `app/utils/` — núcleo sem dependência do Vue, coberto por testes unitários:
  - `graphql.ts`, `api-client.ts`, `session-store.ts` e `format.ts` ficam no pacote
    compartilhado [`packages/web-core`](../../packages/web-core/README.md) (alias
    `#web-core`), usado também pelo painel. O cliente anexa o token e o renova uma única
    vez (compartilhada) quando expira; `app/utils/format.ts` reexporta os formatadores
    para o auto-import do Nuxt.
  - `progress-saver.ts`: salvamento de progresso com debounce.
  - `reader.ts`: preferências do leitor, mapeamento de teclas/toques, pré-carregamento.
- `app/composables/` — estado compartilhado (`useSession`, `useApi`, `useTheme`,
  `useReaderSettings`, `useAsync`).
- Toda requisição tem limite de tempo (`REQUEST_TIMEOUT_MS`, 20 s, em
  `packages/web-core/src/graphql.ts`). O erro `TIMEOUT` conta como passageiro; para o que
  demora mais, passe `timeoutMs`. Uma mutação sem resposta pode ter sido feita.
- `useReturn` (em `packages/ui`) roda algo quando a pessoa volta para a tela ou a internet
  retorna. O `useAsync`, comum ao leitor e ao painel, já o usa para repetir falhas passageiras.
- `app/graphql/` — documentos GraphQL e tipos das respostas.

## Visualizador

- Modos: vertical (rolagem contínua), horizontal (rolagem lateral com encaixe) e
  página a página. Padrão vem de `readingDirection` da obra (`VERTICAL` → vertical,
  `RTL`/`LTR` → página a página na direção correspondente); o usuário pode mudar.
- Direção RTL/LTR inverte setas, toques laterais, gestos de deslizar e o controle de página.
- Ajuste à tela (padrão), à largura, à altura ou tamanho original; zoom de 50% a 300%;
  tela cheia (botão ou tecla `F`); temas claro, escuro e sépia.
- A página abre sempre abaixo da barra superior, em todos os modos; a barra só passa por
  cima das páginas durante a leitura, com a tela rolada. Nos modos página a página,
  página dupla e horizontal, a barra inferior também tem espaço próprio. No modo vertical, a largura
  máxima da coluna vale para todos os ajustes (o zoom amplia a partir dela).
- Comentários (`CommentsDrawer`, `CommentItem`, `CommentForm`) abrem numa gaveta, no fim do
  capítulo e nos ajustes, para não revelar nada durante a leitura. Spoilers ficam cobertos
  até a pessoa pedir; as respostas são carregadas sob demanda.
- "Relatar problema" (`ReportDialog`) abre no fim do capítulo e nos ajustes de leitura, já
  na página atual; os atalhos de teclado ficam parados enquanto ele está aberto.
- Tamanhos em `pageImageStyle`, a partir do espaço real (`--page-w`, `--page-h`), sem
  contar a barra de rolagem nem a barra superior.
- Navegação: setas, PageUp/PageDown, Home/End, toque nas laterais (centro mostra/oculta
  os controles), deslizar, controle deslizante de página e botões de capítulo.
- Cada página pede o arquivo mais leve que ainda fica nítido na tela (`pageSource`): uma das
  cópias da API ou o original, que vale sempre com zoom ou no tamanho original. "Economizar
  dados", nos ajustes, limita a 720 px, também nos downloads. Se a cópia falhar, entra o original.
- Pré-carregamento: apenas as próximas 2–3 páginas e a anterior (`pagesToPreload`);
  no modo vertical as demais usam `loading="lazy"`. O capítulo inteiro nunca é baixado
  de uma vez.
- Se uma imagem falhar (ex.: URL assinada expirada após muito tempo aberta), o leitor
  oferece recarregar, o que busca URLs novas.

## Progresso

1. Cada mudança de página registra `{ chapterId, pageNumber, completed, clientUpdatedAt }`
   com o horário **do momento da leitura**.
2. Após 1,5 s sem mudanças a última posição é enviada (`updateReadingProgress`).
3. Falhas transitórias são repetidas com backoff exponencial (até 60 s); a posição
   pendente fica no `localStorage` e é reenviada na próxima visita.
4. Ao sair do capítulo ou ocultar a aba, o envio é imediato (`keepalive`).
5. O servidor aplica "último a escrever vence" por `clientUpdatedAt`, então um
   dispositivo que estava offline não sobrescreve leitura mais recente de outro.

Ao abrir um capítulo, a leitura continua da página salva; capítulos concluídos abrem
do início e "Continuar" passa a apontar para o próximo capítulo.

## Anúncios

`useAds().adFor(lugar, obra)` é pedido junto com os dados da página, então o anúncio
(`AdSlot`) já entra no lugar certo e reserva o espaço da imagem. Se demorar mais de 1,5 s ou
falhar, a página segue sem ele. No visualizador, só no cartão do fim do capítulo, e nunca na
leitura offline. A exibição conta quando metade do anúncio fica um segundo na tela.

A rede do Google (`useAdNetwork`, `AdNetworkUnit`) só carrega no navegador, depois que a
pessoa aceita em `AdConsent`, e nas páginas de `isNetworkPage`: início, catálogo e obra
de classificação livre. A escolha fica em `localStorage` (`mt.anuncios`) e muda no rodapé ou no
perfil. O código dela só sai da memória recarregando a página; por isso, depois de
carregado, ir para outra página (login, conta, assinatura, leitura) faz uma navegação
completa. Se a rede não tiver anúncio, entra o próprio; sem ele, o espaço fica vazio.

## Google e links compartilhados

O site é uma SPA, e quem lê só o HTML (WhatsApp, Discord, X) não a executa. Por isso o
nginx do leitor pede à API as tags de cada página (`/share/head`) e as põe no HTML antes de
enviar: título, descrição, capa, endereço canônico, `noindex` e dados estruturados. As
respostas ficam 1 minuto no cache dele. Se a API não responder em 2 s, vão as tags gerais.
Na troca de página, `shared-page.client.ts` as remove.

- Aparecem no Google: início, catálogo, obras, coleções da equipe, "Sobre", termos, privacidade e direitos autorais.
- Só têm prévia, com `noindex`: capítulos e listas públicas (levam o nome de uma pessoa).
- Obras adultas: `noindex`, sem capa nem sinopse. Rascunhos e páginas de conta: tags gerais.
- A capa vem de `/share/covers/<id>`, um endereço que não expira, só para obras públicas.
- `/sitemap.xml` e `/robots.txt` também vêm da API. Fora de produção, o `robots.txt`
  bloqueia tudo.

No servidor de desenvolvimento nada disso aparece. `node deploy/web/test.mjs` testa a
imagem de verdade.

## Acessibilidade

Link "pular para o conteúdo", landmarks, rótulos em todos os campos, foco visível,
`aria-live` para carregamento e status de salvamento, `aria-pressed`/`aria-expanded` nos
controles e respeito a `prefers-reduced-motion`. Após cada navegação o
`<NuxtRouteAnnouncer>` lê o título da nova página; destaques de menus e listas têm
contorno no alto contraste do Windows (`forced-colors`). Testes automáticos: axe nas
páginas principais e nos três temas, e reflow sem rolagem lateral a 200% (640 px)
e 400% (320 px) de zoom; abaixo de 360 px o "Entrar" fica só na barra inferior. O cabeçalho `Referrer-Policy: no-referrer`
(meta) evita vazar URLs assinadas e tokens de redefinição.

## Desempenho

- **Primeira pintura:** o `index.html` já traz o esqueleto do cabeçalho
  (`app/spa-loading-template.html`, estilos em `main.css`) e um script que aplica o
  tema salvo antes de pintar (sem "piscar" o tema do sistema). O script é uma linha
  sem `<`, para a CSP por hash da imagem web.
- **Conexões:** `preconnect` para a API (origem de `NUXT_PUBLIC_API_URL`) e, na
  imagem web, para o storage de mídia (`MEDIA_ORIGIN`).
- **Imagens:** `WorkCover` usa `srcset` com as cópias da API e um `sizes` por
  contexto (cartão, destaque, página da obra, miniaturas). A capa principal da obra
  e do destaque carrega com `fetchpriority="high"`; no catálogo as 6 primeiras capas
  carregam de imediato e o resto com `loading="lazy"`. Fundos desfocados e
  miniaturas usam a menor cópia (`smallestUrl`).
- **Estabilidade:** o conteúdo ocupa pelo menos a altura da tela, então o rodapé não
  "pula" quando os dados chegam (CLS 0 nas telas medidas).

Lighthouse 12, celular (4G lento simulado e CPU 4×), build local, dezembro de 2026:

| Tela | Desempenho | Acessibilidade | Boas práticas | LCP | CLS |
|------|-----------:|---------------:|--------------:|----:|----:|
| Início | 73–82 | 100 | 100 | 3,9–4,7 s | 0 |
| Obra | 75–78 | 100 | 100 | 4,4–4,5 s | 0 |
| Catálogo | 80–82 | 100 | 100 | 4,1 s | 0–0,02 |

Esses números são da SPA, em que a capa só é pedida depois de baixar e executar o app (~130 KB
gzip) e de a consulta GraphQL voltar.

### Páginas desenhadas no servidor

Com `PAGES_URL` ([ADR 0009](../decisions/0009-paginas-publicas-no-servidor.md)), início, catálogo
sem filtros e obras chegam prontos para quem não entrou na conta. Medianas do protótipo, em celular,
com a imagem web e o seed de desenvolvimento, dezembro de 2026:

| Tela | 4G lento aplicado: SPA | Desenhada | 4G lento simulado: SPA | Desenhada |
|------|-----------:|-----------:|-----------:|-----------:|
| Início | 72 (LCP 5,1 s) | 95 (1,8 s) | 85 | 87 |
| Obra | 76 (5,3 s) | 95 (1,9 s) | 88 | 89 |
| Catálogo | 78 (4,8 s) | 97 (1,9 s) | 90 | 91 |

A simulação carrega a página sem freio e calcula o resto, por isso mostra pouco ganho.

- `useAsync(fn, { key })` pede os dados no servidor e os leva na página. Sem `key`, quem pede é o
  navegador. Se a API não responder, a página não é desenhada e vai a SPA.
- A página do servidor não conhece a conta, o tema nem a escolha sobre anúncios. O que for só do
  navegador entra na lista de `plugins/00-of-this-browser.client.ts`, ou o valor vazio do servidor
  apagaria o da pessoa.
- A CSP recusa `style="…"`: `server/plugins/drawn.ts` troca por `data-style`, e um script de uma
  linha os aplica antes da primeira pintura.
- Os estilos vão dentro da página, com um nonce posto pelo nginx, e os `<link>` deles ficam no fim do corpo. Eles
  têm `disabled`: o app os encontra, mas o navegador não baixa os arquivos de novo. Só depois que a página abre eles
  são baixados, para o site abrir sem internet.
  Juntar tudo num arquivo só foi testado e atrasou a primeira imagem na tela.
- O que aparece na primeira tela precisa vir com a página: o que chega depois empurra o resto. O teste
  `e2e/tests/shifts.spec.ts` mede isso. As fontes de espera (`fonts.css`) têm a largura das definitivas; se
  trocar uma fonte, meça de novo.
- Para testar: `node deploy/web/test.mjs` com a imagem. O servidor de desenvolvimento só usa a SPA.

## App instalável (PWA)

`public/manifest.webmanifest` (nome, ícones normal e *maskable*, `standalone`) e
`public/sw.js`, registrado por `plugins/service-worker.client.ts` depois do
carregamento (em desenvolvimento, como `/sw.js?dev`, só com o push):

| Pedido | Estratégia |
|--------|------------|
| `/_nuxt/*` (com hash) | cache primeiro; guarda os 120 mais recentes |
| ícones, fontes, manifesto | do cache, atualizando em segundo plano |
| navegação | rede primeiro; sem rede, a última casca do app (`/200.html`, guardada a cada visita) |
| API, mídia (outras origens) | não interceptados: nada de dados do usuário nem URLs assinadas no cache |

Um deploy novo é percebido na próxima navegação (o HTML vem da rede e aponta
para os arquivos novos). Para mudar a estratégia, troque `VERSION` em `sw.js`: os
caches antigos são apagados na ativação. Os testes E2E bloqueiam o service worker,
exceto `tests/pwa.spec.ts`, `tests/deliveries.spec.ts` e `tests/downloads.spec.ts`.

Os capítulos baixados ficam no IndexedDB (`utils/download-store.ts`), não no cache do
service worker. A fila fica no `localStorage` (`mt.download-queue`), um capítulo por vez e uma aba
por vez. `useDownloads` baixa, expira e confere com a API; `plugins/zz-offline.client.ts`
faz isso ao abrir o site e quando a internet volta, junto com o progresso não enviado.
Sem internet, a conta vista por último (`mt.user`) mantém a pessoa dentro do site.
As páginas são guardadas uma a uma: `mt.download-part` diz de qual capítulo são as que já chegaram
e em que versão, para o download continuar dali ou recomeçar se o capítulo mudou.

**Push:** `usePush` pede a permissão, inscreve o navegador e o registra na sessão;
ao entrar de novo, registra outra vez. O clique só abre páginas do próprio site.
